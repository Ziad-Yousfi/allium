using System.IO;
using System.Text.Json;

namespace Allium;

public static class Store
{
    private static string AppData =>
        Environment.GetFolderPath(Environment.SpecialFolder.ApplicationData);

    public static string Dir => Path.Combine(AppData, "Allium");

    public static string DbPath => Path.Combine(Dir, "allium_chats.db");

    private static string ConfigPath => Path.Combine(Dir, "config.json");

    public static void EnsureFolders()
    {
        Directory.CreateDirectory(Dir);
        MigrateDatabase();
        MigrateSettings();
    }

    /// <summary>Reprend la base d'une version précédente (ou de l'ancien nom) au premier lancement.</summary>
    private static void MigrateDatabase()
    {
        if (File.Exists(DbPath)) return;

        var candidates = new List<string>
        {
            Path.Combine(AppData, "Garlic", "garlic_chats.db"),
            Path.Combine(Directory.GetCurrentDirectory(), "allium_chats.db"),
            Path.Combine(Directory.GetCurrentDirectory(), "garlic_chats.db"),
        };

        var dir = new DirectoryInfo(AppContext.BaseDirectory);
        for (var i = 0; i < 5 && dir is not null; i++)
        {
            candidates.Add(Path.Combine(dir.FullName, "allium_chats.db"));
            candidates.Add(Path.Combine(dir.FullName, "garlic_chats.db"));
            dir = dir.Parent;
        }

        foreach (var candidate in candidates)
        {
            try
            {
                if (File.Exists(candidate))
                {
                    File.Copy(candidate, DbPath);
                    return;
                }
            }
            catch
            {
                /* on continue */
            }
        }
    }

    /// <summary>Reprend les réglages de l'ancien dossier (adresse, clé, thème).</summary>
    private static void MigrateSettings()
    {
        if (File.Exists(ConfigPath)) return;
        try
        {
            var old = Path.Combine(AppData, "Garlic", "config.json");
            if (File.Exists(old)) File.Copy(old, ConfigPath);
        }
        catch
        {
            /* réglages par défaut */
        }
    }

    public static string WebRoot()
    {
        var local = Path.Combine(AppContext.BaseDirectory, "www");
        if (File.Exists(Path.Combine(local, "index.html"))) return local;

        var dir = new DirectoryInfo(AppContext.BaseDirectory);
        for (var i = 0; i < 6 && dir is not null; i++)
        {
            var candidate = Path.Combine(dir.FullName, "dist");
            if (File.Exists(Path.Combine(candidate, "index.html"))) return candidate;
            dir = dir.Parent;
        }
        return local;
    }

    public static Settings Load()
    {
        try
        {
            if (File.Exists(ConfigPath))
            {
                var raw = File.ReadAllText(ConfigPath);
                var settings = JsonSerializer.Deserialize<Settings>(raw, Json.Options);
                if (settings is not null) return settings;
            }
        }
        catch
        {
            /* réglages par défaut */
        }
        return new Settings();
    }

    public static void Save(Settings settings)
    {
        Directory.CreateDirectory(Dir);
        File.WriteAllText(ConfigPath, JsonSerializer.Serialize(settings, Json.Pretty));
    }
}
