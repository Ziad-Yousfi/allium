using Microsoft.Data.Sqlite;

namespace Allium;

public static class Db
{
    private static string ConnectionString =>
        new SqliteConnectionStringBuilder { DataSource = Store.DbPath }.ToString();

    private static SqliteConnection Open()
    {
        var conn = new SqliteConnection(ConnectionString);
        conn.Open();
        return conn;
    }

    internal static string Now() => DateTime.UtcNow.ToString("yyyy-MM-ddTHH:mm:ssZ");

    public static void Init()
    {
        using var conn = Open();
        using var cmd = conn.CreateCommand();
        cmd.CommandText = @"
            CREATE TABLE IF NOT EXISTS chats (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                title TEXT NOT NULL DEFAULT 'Nouveau chat',
                model TEXT NOT NULL,
                created_at TEXT NOT NULL,
                updated_at TEXT NOT NULL
            );
            CREATE TABLE IF NOT EXISTS messages (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                chat_id INTEGER NOT NULL,
                role TEXT NOT NULL,
                content TEXT NOT NULL,
                model TEXT,
                created_at TEXT NOT NULL,
                FOREIGN KEY (chat_id) REFERENCES chats(id) ON DELETE CASCADE
            );
            CREATE INDEX IF NOT EXISTS idx_messages_chat ON messages(chat_id, id);";
        cmd.ExecuteNonQuery();
    }

    public static List<ChatDto> ListChats()
    {
        var list = new List<ChatDto>();
        using var conn = Open();
        using var cmd = conn.CreateCommand();
        cmd.CommandText =
            "SELECT id, title, model, created_at, updated_at FROM chats ORDER BY updated_at DESC, id DESC";
        using var reader = cmd.ExecuteReader();
        while (reader.Read())
        {
            list.Add(new ChatDto
            {
                Id = reader.GetInt64(0),
                Title = reader.GetString(1),
                Model = reader.GetString(2),
                CreatedAt = reader.GetString(3),
                UpdatedAt = reader.GetString(4),
            });
        }
        return list;
    }

    public static ChatDto CreateChat(string model)
    {
        var now = Now();
        using var conn = Open();
        using var cmd = conn.CreateCommand();
        cmd.CommandText =
            "INSERT INTO chats (title, model, created_at, updated_at) VALUES ('Nouveau chat', $m, $c, $u); SELECT last_insert_rowid();";
        cmd.Parameters.AddWithValue("$m", model);
        cmd.Parameters.AddWithValue("$c", now);
        cmd.Parameters.AddWithValue("$u", now);
        var id = (long)(cmd.ExecuteScalar() ?? 0L);
        return new ChatDto
        {
            Id = id,
            Title = "Nouveau chat",
            Model = model,
            CreatedAt = now,
            UpdatedAt = now,
        };
    }

    public static void RenameChat(long chatId, string title)
    {
        using var conn = Open();
        using var cmd = conn.CreateCommand();
        cmd.CommandText = "UPDATE chats SET title = $t WHERE id = $id";
        cmd.Parameters.AddWithValue("$t", title);
        cmd.Parameters.AddWithValue("$id", chatId);
        cmd.ExecuteNonQuery();
    }

    public static void SetChatModel(long chatId, string model)
    {
        using var conn = Open();
        using var cmd = conn.CreateCommand();
        cmd.CommandText = "UPDATE chats SET model = $m, updated_at = $u WHERE id = $id";
        cmd.Parameters.AddWithValue("$m", model);
        cmd.Parameters.AddWithValue("$u", Now());
        cmd.Parameters.AddWithValue("$id", chatId);
        cmd.ExecuteNonQuery();
    }

    public static void DeleteChat(long chatId)
    {
        using var conn = Open();
        using (var cmd = conn.CreateCommand())
        {
            cmd.CommandText = "DELETE FROM messages WHERE chat_id = $id";
            cmd.Parameters.AddWithValue("$id", chatId);
            cmd.ExecuteNonQuery();
        }
        using (var cmd = conn.CreateCommand())
        {
            cmd.CommandText = "DELETE FROM chats WHERE id = $id";
            cmd.Parameters.AddWithValue("$id", chatId);
            cmd.ExecuteNonQuery();
        }
    }

    public static List<MessageDto> GetMessages(long chatId)
    {
        var list = new List<MessageDto>();
        using var conn = Open();
        using var cmd = conn.CreateCommand();
        cmd.CommandText =
            "SELECT id, role, content, model, created_at FROM messages WHERE chat_id = $id ORDER BY id ASC";
        cmd.Parameters.AddWithValue("$id", chatId);
        using var reader = cmd.ExecuteReader();
        while (reader.Read())
        {
            list.Add(new MessageDto
            {
                Id = reader.GetInt64(0),
                Role = reader.GetString(1),
                Content = reader.GetString(2),
                Model = reader.IsDBNull(3) ? null : reader.GetString(3),
                CreatedAt = reader.GetString(4),
            });
        }
        return list;
    }

    public static MessageDto InsertMessage(long chatId, string role, string content, string? model)
    {
        var now = Now();
        using var conn = Open();
        using var cmd = conn.CreateCommand();
        cmd.CommandText =
            "INSERT INTO messages (chat_id, role, content, model, created_at) VALUES ($c, $r, $t, $m, $d); SELECT last_insert_rowid();";
        cmd.Parameters.AddWithValue("$c", chatId);
        cmd.Parameters.AddWithValue("$r", role);
        cmd.Parameters.AddWithValue("$t", content);
        cmd.Parameters.AddWithValue("$m", (object?)model ?? DBNull.Value);
        cmd.Parameters.AddWithValue("$d", now);
        var id = (long)(cmd.ExecuteScalar() ?? 0L);
        return new MessageDto
        {
            Id = id,
            Role = role,
            Content = content,
            Model = model,
            CreatedAt = now,
        };
    }

    public static void UpdateChat(long chatId, string model, string firstMessage)
    {
        using var conn = Open();
        using var cmd = conn.CreateCommand();
        cmd.CommandText = "UPDATE chats SET model = $m, updated_at = $u WHERE id = $id";
        cmd.Parameters.AddWithValue("$m", model);
        cmd.Parameters.AddWithValue("$u", Now());
        cmd.Parameters.AddWithValue("$id", chatId);
        cmd.ExecuteNonQuery();

        var flat = string.Join(" ", firstMessage.Split(
            new[] { ' ', '\n', '\r', '\t' }, StringSplitOptions.RemoveEmptyEntries));
        var title = flat.Length > 52 ? flat[..52].TrimEnd() + "…" : flat;

        using var titleCmd = conn.CreateCommand();
        titleCmd.CommandText =
            "UPDATE chats SET title = $t WHERE id = $id AND (title = 'Nouveau chat' OR title = '' OR title IS NULL)";
        titleCmd.Parameters.AddWithValue("$t", title);
        titleCmd.Parameters.AddWithValue("$id", chatId);
        titleCmd.ExecuteNonQuery();
    }

    public static void DeleteMessage(long messageId)
    {
        using var conn = Open();
        using var cmd = conn.CreateCommand();
        cmd.CommandText = "DELETE FROM messages WHERE id = $id";
        cmd.Parameters.AddWithValue("$id", messageId);
        cmd.ExecuteNonQuery();
    }

    public static List<Dictionary<string, string>> History(long chatId)
    {
        var list = new List<Dictionary<string, string>>();
        foreach (var message in GetMessages(chatId))
        {
            if (message.Role is "user" or "assistant")
            {
                list.Add(new Dictionary<string, string>
                {
                    ["role"] = message.Role,
                    ["content"] = message.Content,
                });
            }
        }
        return list;
    }
}
