using Microsoft.UI.Xaml;

namespace MdSuite;

public partial class App : Application
{
    private ReaderWindow? window;

    public App()
    {
        InitializeComponent();
        // Windows only reports a code, so keep what went wrong.
        UnhandledException += (_, failure) => File.WriteAllText(
            Path.Combine(Path.GetTempPath(), "MdSuite-error.txt"), $"{failure.Message}\n{failure.Exception}");
    }

    protected override void OnLaunched(LaunchActivatedEventArgs args)
    {
        window = new ReaderWindow();
        window.Activate();
        window.Open(Environment.GetCommandLineArgs()[1..].Select(Path.GetFullPath).ToArray());
    }
}
