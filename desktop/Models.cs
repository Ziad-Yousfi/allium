using System.Text.Json;
using System.Text.Json.Serialization;

namespace Allium;

public static class Json
{
    public static readonly JsonSerializerOptions Options = new()
    {
        PropertyNamingPolicy = JsonNamingPolicy.CamelCase,
        WriteIndented = false,
    };

    public static readonly JsonSerializerOptions Pretty = new(Options) { WriteIndented = true };
}

public sealed class Settings
{
    // Aucune clé dans le code : elle se saisit dans Paramètres et reste
    // dans %APPDATA%\Allium\config.json, hors du dépôt Git.
    [JsonPropertyName("base_url")]
    public string BaseUrl { get; set; } = "http://127.0.0.1:8080/v1";

    [JsonPropertyName("api_key")]
    public string ApiKey { get; set; } = "";

    [JsonPropertyName("model")]
    public string Model { get; set; } = "Qwen3.5-9B";

    [JsonPropertyName("theme")]
    public string Theme { get; set; } = "emerald";
}

public sealed class ChatDto
{
    [JsonPropertyName("id")] public long Id { get; set; }
    [JsonPropertyName("title")] public string Title { get; set; } = "";
    [JsonPropertyName("model")] public string Model { get; set; } = "";
    [JsonPropertyName("created_at")] public string CreatedAt { get; set; } = "";
    [JsonPropertyName("updated_at")] public string UpdatedAt { get; set; } = "";
}

public sealed class MessageDto
{
    [JsonPropertyName("id")] public long Id { get; set; }
    [JsonPropertyName("role")] public string Role { get; set; } = "";
    [JsonPropertyName("content")] public string Content { get; set; } = "";
    [JsonPropertyName("model")] public string? Model { get; set; }
    [JsonPropertyName("created_at")] public string CreatedAt { get; set; } = "";
}
