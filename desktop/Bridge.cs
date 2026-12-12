using System.Collections.Concurrent;
using System.Text.Json;

namespace Allium;

/// <summary>Reçoit les commandes de l'interface web et renvoie le résultat.</summary>
public sealed class Bridge
{
    private readonly Action<string, object?> _emit;
    private readonly ConcurrentDictionary<long, CancellationTokenSource> _cancellations = new();

    public Bridge(Action<string, object?> emit) => _emit = emit;

    private static long Long(JsonElement args, string name) =>
        args.TryGetProperty(name, out var value) && value.ValueKind == JsonValueKind.Number
            ? value.GetInt64()
            : 0L;

    private static string Text(JsonElement args, string name) =>
        args.TryGetProperty(name, out var value) && value.ValueKind == JsonValueKind.String
            ? value.GetString() ?? ""
            : "";

    public async Task<object?> HandleAsync(string cmd, JsonElement args)
    {
        switch (cmd)
        {
            case "get_settings":
                return Store.Load();

            case "save_settings":
            {
                var settings = args.TryGetProperty("settings", out var value)
                    ? value.Deserialize<Settings>(Json.Options) ?? new Settings()
                    : new Settings();
                Store.Save(settings);
                return null;
            }

            case "list_models":
            {
                var settings = Store.Load();
                try
                {
                    var models = await Api.ModelsAsync(settings, CancellationToken.None);
                    if (models.Count > 0) return models;
                }
                catch
                {
                    /* serveur injoignable */
                }
                return new List<string>();
            }

            case "list_chats":
                return Db.ListChats();

            case "create_chat":
                return Db.CreateChat(Text(args, "model"));

            case "rename_chat":
                Db.RenameChat(Long(args, "chatId"), Text(args, "title"));
                return null;

            case "set_chat_model":
                Db.SetChatModel(Long(args, "chatId"), Text(args, "model"));
                return null;

            case "delete_chat":
            {
                var chatId = Long(args, "chatId");
                if (_cancellations.TryRemove(chatId, out var cts)) cts.Cancel();
                Db.DeleteChat(chatId);
                return null;
            }

            case "get_messages":
                return Db.GetMessages(Long(args, "chatId"));

            case "cancel":
            {
                var chatId = Long(args, "chatId");
                if (_cancellations.TryRemove(chatId, out var cts)) cts.Cancel();
                return null;
            }

            case "send_message":
                return await SendAsync(Long(args, "chatId"), Text(args, "text"), Text(args, "model"));

            case "version":
                return Updater.CurrentVersion();

            case "check_update":
                return await Updater.CheckAsync();

            case "install_update":
                return await Updater.InstallAsync(Text(args, "url"));

            default:
                throw new InvalidOperationException($"commande inconnue : {cmd}");
        }
    }

    private async Task<MessageDto> SendAsync(long chatId, string text, string model)
    {
        var settings = Store.Load();
        var user = Db.InsertMessage(chatId, "user", text, null);
        Db.UpdateChat(chatId, model, text);
        var history = Db.History(chatId);

        using var cts = new CancellationTokenSource();
        _cancellations[chatId] = cts;

        try
        {
            var (content, used) = await Api.ChatAsync(
                settings,
                model,
                history,
                delta => _emit("allium://delta", new { chat_id = chatId, text = delta }),
                cts.Token);

            var message = Db.InsertMessage(chatId, "assistant", content, used);
            _emit("allium://done", new { chat_id = chatId, message });
            return message;
        }
        catch (Exception ex)
        {
            try
            {
                Db.DeleteMessage(user.Id);
            }
            catch
            {
                /* la base a peut-être changé */
            }
            var message = ex is OperationCanceledException ? "génération arrêtée" : ex.Message;
            _emit("allium://error", new { chat_id = chatId, message });
            throw new Exception(message);
        }
        finally
        {
            _cancellations.TryRemove(chatId, out _);
        }
    }
}
