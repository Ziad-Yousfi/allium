using System.IO;
using System.Net.Http;
using System.Net.Http.Headers;
using System.Text;
using System.Text.Json;

namespace Allium;

public sealed class ApiError : Exception
{
    public ApiError(string message) : base(message) { }
}

public static class Api
{
    private static readonly HttpClient Http = new()
    {
        Timeout = TimeSpan.FromMinutes(10),
    };

    private static string Url(Settings settings) =>
        settings.BaseUrl.TrimEnd('/') + "/chat/completions";

    /// <summary>Corps JSON complet : le serveur exige un Content-Length.</summary>
    private static StringContent Body(object payload) =>
        new(JsonSerializer.Serialize(payload, Json.Options), Encoding.UTF8, "application/json");

    public static async Task<List<string>> ModelsAsync(Settings settings, CancellationToken ct)
    {
        using var request = new HttpRequestMessage(
            HttpMethod.Get, settings.BaseUrl.TrimEnd('/') + "/models");
        request.Headers.Authorization = new AuthenticationHeaderValue("Bearer", settings.ApiKey);

        using var timeout = CancellationTokenSource.CreateLinkedTokenSource(ct);
        timeout.CancelAfter(TimeSpan.FromSeconds(8));
        using var response = await Http.SendAsync(request, timeout.Token);
        if (!response.IsSuccessStatusCode)
            throw new ApiError($"le serveur a répondu {(int)response.StatusCode}");

        var raw = await response.Content.ReadAsStringAsync(timeout.Token);
        using var doc = JsonDocument.Parse(raw);
        var models = new List<string>();
        if (doc.RootElement.TryGetProperty("data", out var data) &&
            data.ValueKind == JsonValueKind.Array)
        {
            foreach (var item in data.EnumerateArray())
            {
                if (item.TryGetProperty("id", out var id) && id.ValueKind == JsonValueKind.String)
                {
                    var name = id.GetString();
                    if (!string.IsNullOrWhiteSpace(name)) models.Add(name);
                }
            }
        }
        return models;
    }

    /// <summary>Envoie l'historique et diffuse la réponse morceau par morceau.</summary>
    public static async Task<(string Content, string Model)> ChatAsync(
        Settings settings,
        string model,
        List<Dictionary<string, string>> history,
        Action<string> onDelta,
        CancellationToken ct)
    {
        var payload = new
        {
            model,
            messages = history,
            stream = true,
            max_tokens = 2048,
        };

        using var request = new HttpRequestMessage(HttpMethod.Post, Url(settings))
        {
            Content = Body(payload),
        };
        request.Headers.Authorization = new AuthenticationHeaderValue("Bearer", settings.ApiKey);

        using var response = await Http.SendAsync(request, HttpCompletionOption.ResponseHeadersRead, ct);
        if (!response.IsSuccessStatusCode)
        {
            var body = await response.Content.ReadAsStringAsync(ct);
            throw new ApiError(HttpError((int)response.StatusCode, body));
        }

        var builder = new StringBuilder();
        var used = model;
        await using var stream = await response.Content.ReadAsStreamAsync(ct);
        using var reader = new StreamReader(stream, Encoding.UTF8);

        try
        {
        while (!ct.IsCancellationRequested)
        {
            var line = await reader.ReadLineAsync(ct);
            if (line is null) break;
            if (!line.StartsWith("data:")) continue;

            var data = line[5..].Trim();
            if (data.Length == 0) continue;
            if (data == "[DONE]") break;

            JsonDocument doc;
            try
            {
                doc = JsonDocument.Parse(data);
            }
            catch
            {
                continue;
            }

            using (doc)
            {
                var root = doc.RootElement;
                if (root.TryGetProperty("model", out var name) && name.ValueKind == JsonValueKind.String)
                {
                    used = name.GetString() ?? model;
                }
                if (root.TryGetProperty("choices", out var choices) &&
                    choices.ValueKind == JsonValueKind.Array &&
                    choices.GetArrayLength() > 0)
                {
                    var choice = choices[0];
                    if (choice.TryGetProperty("delta", out var delta) &&
                        delta.TryGetProperty("content", out var content) &&
                        content.ValueKind == JsonValueKind.String)
                    {
                        var piece = content.GetString();
                        if (!string.IsNullOrEmpty(piece))
                        {
                            builder.Append(piece);
                            onDelta(builder.ToString());
                        }
                    }
                }
            }
        }
        }
        catch (OperationCanceledException)
        {
            // L'utilisateur a arrêté : on garde le texte déjà reçu.
        }

        if (builder.Length == 0)
        {
            if (ct.IsCancellationRequested) throw new ApiError("génération arrêtée");
            return await PlainAsync(settings, model, history, ct);
        }

        return (builder.ToString(), used);
    }

    private static async Task<(string Content, string Model)> PlainAsync(
        Settings settings,
        string model,
        List<Dictionary<string, string>> history,
        CancellationToken ct)
    {
        var payload = new
        {
            model,
            messages = history,
            stream = false,
            max_tokens = 2048,
        };

        using var request = new HttpRequestMessage(HttpMethod.Post, Url(settings))
        {
            Content = Body(payload),
        };
        request.Headers.Authorization = new AuthenticationHeaderValue("Bearer", settings.ApiKey);

        using var response = await Http.SendAsync(request, ct);
        var raw = await response.Content.ReadAsStringAsync(ct);
        if (!response.IsSuccessStatusCode)
            throw new ApiError(HttpError((int)response.StatusCode, raw));

        using var doc = JsonDocument.Parse(raw);
        if (doc.RootElement.TryGetProperty("error", out _))
            throw new ApiError(HttpError(0, raw));

        var content = "";
        var used = model;
        if (doc.RootElement.TryGetProperty("choices", out var choices) &&
            choices.ValueKind == JsonValueKind.Array && choices.GetArrayLength() > 0)
        {
            var choice = choices[0];
            if (choice.TryGetProperty("message", out var message) &&
                message.TryGetProperty("content", out var text) &&
                text.ValueKind == JsonValueKind.String)
            {
                content = text.GetString() ?? "";
            }
        }
        if (doc.RootElement.TryGetProperty("model", out var name) && name.ValueKind == JsonValueKind.String)
            used = name.GetString() ?? model;

        if (string.IsNullOrWhiteSpace(content))
            throw new ApiError("le serveur a renvoyé une réponse vide");

        return (content, used);
    }

    private static string HttpError(int code, string body)
    {
        var message = body.Trim();
        try
        {
            using var doc = JsonDocument.Parse(body);
            if (doc.RootElement.TryGetProperty("error", out var error))
            {
                if (error.ValueKind == JsonValueKind.String)
                {
                    message = error.GetString() ?? message;
                }
                else if (error.ValueKind == JsonValueKind.Object)
                {
                    if (error.TryGetProperty("message", out var text) &&
                        text.ValueKind == JsonValueKind.String)
                        message = text.GetString() ?? message;

                    if (error.TryGetProperty("code", out var detail))
                    {
                        var value = detail.ValueKind == JsonValueKind.String
                            ? detail.GetString()
                            : detail.ToString();
                        if (!string.IsNullOrWhiteSpace(value)) message = $"{message} ({value})";
                    }
                }
            }
        }
        catch
        {
            /* corps non JSON */
        }

        if (string.IsNullOrWhiteSpace(message)) message = "erreur du serveur";
        return code == 0 ? message : $"HTTP {code} : {message}";
    }
}
