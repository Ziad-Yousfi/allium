using System.IO;

namespace Allium;

/// <summary>Vérifie la base, les fichiers web et le serveur sans ouvrir de fenêtre.</summary>
public static class SelfTest
{
    public static int Run()
    {
        var lines = new List<string>();
        var code = 0;
        try
        {
            Store.EnsureFolders();
            Db.Init();

            var settings = Store.Load();
            lines.Add($"db={Store.DbPath}");
            lines.Add($"base_url={settings.BaseUrl}");
            lines.Add($"model={settings.Model}");

            var web = Store.WebRoot();
            lines.Add($"web_root={web}");
            lines.Add($"web_index={File.Exists(Path.Combine(web, "index.html"))}");

            var chats = Db.ListChats();
            lines.Add($"chats={chats.Count}");
            foreach (var chat in chats)
            {
                lines.Add($"  chat #{chat.Id} \"{chat.Title}\" [{chat.Model}] messages={Db.GetMessages(chat.Id).Count}");
            }

            var roundtrip = Db.CreateChat(settings.Model);
            Db.InsertMessage(roundtrip.Id, "user", "selftest", null);
            lines.Add($"create_chat=ok id={roundtrip.Id}");
            lines.Add($"messages_after_insert={Db.GetMessages(roundtrip.Id).Count}");
            Db.DeleteChat(roundtrip.Id);
            lines.Add($"delete_chat=ok remaining={Db.ListChats().Count}");

            try
            {
                var models = Api.ModelsAsync(settings, CancellationToken.None).GetAwaiter().GetResult();
                lines.Add($"models={string.Join(", ", models)}");
            }
            catch (Exception ex)
            {
                lines.Add($"models_error={ex.Message}");
            }

            try
            {
                var update = Updater.CheckAsync().GetAwaiter().GetResult();
                lines.Add(
                    $"update current={update.Current} latest={update.Latest} " +
                    $"available={update.Available} asset={update.AssetUrl}");
            }
            catch (Exception ex)
            {
                lines.Add($"update_error={ex.Message}");
            }
        }
        catch (Exception ex)
        {
            lines.Add($"fatal={ex}");
            code = 1;
        }

        var path = Path.Combine(Store.Dir, "selftest.log");
        File.WriteAllLines(path, lines);
        Console.WriteLine(string.Join(Environment.NewLine, lines));
        return code;
    }
}
