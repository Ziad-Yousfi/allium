using System.Diagnostics;
using System.IO;
using System.Net.Http;
using System.Reflection;
using System.Text.Json;

namespace Allium;

public sealed class UpdateInfo
{
    [System.Text.Json.Serialization.JsonPropertyName("current")]
    public string Current { get; set; } = "";

    [System.Text.Json.Serialization.JsonPropertyName("latest")]
    public string Latest { get; set; } = "";

    [System.Text.Json.Serialization.JsonPropertyName("available")]
    public bool Available { get; set; }

    [System.Text.Json.Serialization.JsonPropertyName("page")]
    public string Page { get; set; } = "";

    [System.Text.Json.Serialization.JsonPropertyName("asset_url")]
    public string AssetUrl { get; set; } = "";

    [System.Text.Json.Serialization.JsonPropertyName("asset_size")]
    public long AssetSize { get; set; }
}

/// <summary>Cherche une version plus récente sur GitHub et lance son installateur.</summary>
public static class Updater
{
    private const string LatestUrl =
        "https://api.github.com/repos/Ziad-Yousfi/allium/releases/latest";

    private static readonly HttpClient Http = new() { Timeout = TimeSpan.FromMinutes(5) };

    public static string CurrentVersion()
    {
        var version = Assembly.GetExecutingAssembly().GetName().Version;
        if (version is null) return "0.0.0";
        return $"{version.Major}.{version.Minor}.{version.Build}";
    }

    private static Version Parse(string text)
    {
        var clean = text.Trim().TrimStart('v', 'V');
        var cut = clean.IndexOfAny(['-', '+']);
        if (cut >= 0) clean = clean[..cut];
        return Version.TryParse(clean, out var version) ? version : new Version(0, 0, 0);
    }

    public static async Task<UpdateInfo> CheckAsync()
    {
        var current = CurrentVersion();

        using var request = new HttpRequestMessage(HttpMethod.Get, LatestUrl);
        request.Headers.UserAgent.ParseAdd("Allium-Updater");
        request.Headers.Accept.ParseAdd("application/vnd.github+json");

        using var response = await Http.SendAsync(request);
        if (response.StatusCode == System.Net.HttpStatusCode.NotFound)
            throw new InvalidOperationException(
                "aucune version publiée sur GitHub pour le moment");

        if (!response.IsSuccessStatusCode)
            throw new InvalidOperationException(
                $"GitHub a répondu {(int)response.StatusCode}");

        var raw = await response.Content.ReadAsStringAsync();
        using var doc = JsonDocument.Parse(raw);
        var root = doc.RootElement;

        var tag = root.TryGetProperty("tag_name", out var tagValue) ? tagValue.GetString() ?? "" : "";
        var info = new UpdateInfo
        {
            Current = current,
            Latest = tag.TrimStart('v', 'V'),
            Page = root.TryGetProperty("html_url", out var url) ? url.GetString() ?? "" : "",
        };

        if (root.TryGetProperty("assets", out var assets) && assets.ValueKind == JsonValueKind.Array)
        {
            foreach (var asset in assets.EnumerateArray())
            {
                var name = asset.TryGetProperty("name", out var n) ? n.GetString() ?? "" : "";
                if (!name.StartsWith("Allium-Setup", StringComparison.OrdinalIgnoreCase) ||
                    !name.EndsWith(".exe", StringComparison.OrdinalIgnoreCase))
                    continue;

                info.AssetUrl = asset.TryGetProperty("browser_download_url", out var d)
                    ? d.GetString() ?? ""
                    : "";
                info.AssetSize = asset.TryGetProperty("size", out var s) ? s.GetInt64() : 0;
                break;
            }
        }

        info.Available = Parse(info.Latest) > Parse(current);
        return info;
    }

    /// <summary>Télécharge l'installateur puis le lance. L'application se ferme ensuite.</summary>
    public static async Task<string> InstallAsync(string url)
    {
        if (string.IsNullOrWhiteSpace(url))
            throw new InvalidOperationException("aucun installateur à télécharger");

        if (!url.StartsWith("https://github.com/Ziad-Yousfi/allium/", StringComparison.OrdinalIgnoreCase))
            throw new InvalidOperationException("adresse de mise à jour non reconnue");

        var path = Path.Combine(Path.GetTempPath(), "Allium-Setup-update.exe");
        await using (var target = File.Create(path))
        using (var response = await Http.GetAsync(url, HttpCompletionOption.ResponseHeadersRead))
        {
            response.EnsureSuccessStatusCode();
            await response.Content.CopyToAsync(target);
        }

        Process.Start(new ProcessStartInfo(path) { UseShellExecute = true });

        // Laisse l'installateur démarrer, puis ferme l'application pour libérer les fichiers.
        _ = Task.Run(async () =>
        {
            await Task.Delay(1200);
            System.Windows.Application.Current?.Dispatcher.Invoke(
                () => System.Windows.Application.Current.Shutdown());
        });

        return path;
    }
}
