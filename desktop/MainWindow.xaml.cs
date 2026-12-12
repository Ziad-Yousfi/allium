using System.IO;
using System.Runtime.InteropServices;
using System.Text.Json;
using System.Windows;
using System.Windows.Interop;
using Microsoft.Web.WebView2.Core;

namespace Allium;

public partial class MainWindow : Window
{
    private readonly bool _dev;
    private Bridge? _bridge;
    private bool _ready;

    public MainWindow(bool dev)
    {
        _dev = dev;
        InitializeComponent();
        Loaded += OnLoaded;
        SourceInitialized += (_, _) => DarkTitleBar();
        StateChanged += OnStateChanged;
    }

    private async void OnLoaded(object sender, RoutedEventArgs e)
    {
        try
        {
            var userData = Path.Combine(Store.Dir, "WebView2");
            Directory.CreateDirectory(userData);
            var environment = await CoreWebView2Environment.CreateAsync(null, userData);
            await Web.EnsureCoreWebView2Async(environment);

            var core = Web.CoreWebView2;
            core.Settings.IsStatusBarEnabled = false;
            core.Settings.IsZoomControlEnabled = false;
            core.Settings.AreDevToolsEnabled = _dev;
            core.Settings.IsSwipeNavigationEnabled = false;
            core.Settings.IsGeneralAutofillEnabled = false;
            core.Settings.IsPasswordAutosaveEnabled = false;
            core.Settings.AreDefaultContextMenusEnabled = false;

            _bridge = new Bridge(Emit);
            core.WebMessageReceived += OnMessage;

            if (_dev)
            {
                core.Navigate("http://127.0.0.1:5173");
            }
            else
            {
                var root = Store.WebRoot();
                core.SetVirtualHostNameToFolderMapping(
                    "allium.local", root, CoreWebView2HostResourceAccessKind.Allow);
                core.Navigate("https://allium.local/index.html");
            }

            _ready = true;
        }
        catch (Exception ex)
        {
            MessageBox.Show(
                "Impossible de démarrer l'interface.\n\n" + ex.Message,
                "Allium",
                MessageBoxButton.OK,
                MessageBoxImage.Error);
            Close();
        }
    }

    /// <summary>Fenêtre réduite : on met la page en pause pour libérer la mémoire.</summary>
    private async void OnStateChanged(object? sender, EventArgs e)
    {
        if (!_ready || Web.CoreWebView2 is not { } core) return;

        try
        {
            if (WindowState == WindowState.Minimized)
            {
                core.MemoryUsageTargetLevel = CoreWebView2MemoryUsageTargetLevel.Low;
                await core.TrySuspendAsync();
            }
            else
            {
                core.MemoryUsageTargetLevel = CoreWebView2MemoryUsageTargetLevel.Normal;
                core.Resume();
            }
        }
        catch
        {
            /* le moteur décide, ce n'est pas bloquant */
        }
    }

    private async void OnMessage(object? sender, CoreWebView2WebMessageReceivedEventArgs e)
    {
        string? raw;
        try
        {
            raw = e.TryGetWebMessageAsString();
        }
        catch
        {
            return;
        }
        if (string.IsNullOrEmpty(raw) || _bridge is null) return;

        long id;
        string? cmd;
        JsonElement args = default;
        try
        {
            using var doc = JsonDocument.Parse(raw);
            var root = doc.RootElement;
            id = root.GetProperty("id").GetInt64();
            cmd = root.GetProperty("cmd").GetString();
            if (root.TryGetProperty("args", out var value)) args = value.Clone();
        }
        catch
        {
            return;
        }

        object? result = null;
        string? error = null;
        try
        {
            result = await _bridge.HandleAsync(cmd ?? "", args);
        }
        catch (Exception ex)
        {
            error = ex.Message;
        }

        Post(new { id, result, error });
    }

    private void Emit(string name, object? payload)
    {
        Post(new { @event = name, payload });
    }

    private void Post(object message)
    {
        var text = JsonSerializer.Serialize(message, Json.Options);
        if (Dispatcher.CheckAccess())
        {
            Web.CoreWebView2?.PostWebMessageAsJson(text);
        }
        else
        {
            Dispatcher.Invoke(() => Web.CoreWebView2?.PostWebMessageAsJson(text));
        }
    }

    [DllImport("dwmapi.dll", PreserveSig = true)]
    private static extern int DwmSetWindowAttribute(IntPtr hwnd, int attr, ref int value, int size);

    private void DarkTitleBar()
    {
        try
        {
            var hwnd = new WindowInteropHelper(this).Handle;
            var dark = 1;
            if (DwmSetWindowAttribute(hwnd, 20, ref dark, sizeof(int)) != 0)
            {
                DwmSetWindowAttribute(hwnd, 19, ref dark, sizeof(int));
            }
        }
        catch
        {
            /* le titre reste clair, ce n'est pas bloquant */
        }
    }
}
