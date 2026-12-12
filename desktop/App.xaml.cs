using System.Windows;

namespace Allium;

public partial class App : Application
{
    protected override void OnStartup(StartupEventArgs e)
    {
        base.OnStartup(e);

        Store.EnsureFolders();
        Db.Init();

        if (e.Args.Contains("--selftest"))
        {
            // Hors du thread de l'interface : les appels réseau ne doivent pas le bloquer.
            var code = Task.Run(SelfTest.Run).GetAwaiter().GetResult();
            Shutdown(code);
            return;
        }

        var window = new MainWindow(e.Args.Contains("--dev"));
        MainWindow = window;
        window.Show();
    }
}
