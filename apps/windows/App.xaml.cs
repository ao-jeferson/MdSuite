using Microsoft.UI.Xaml;

namespace MdSuite;

public partial class App : Application
{
    private ReaderWindow? window;

    public App() => InitializeComponent();

    protected override void OnLaunched(LaunchActivatedEventArgs args)
    {
        window = new ReaderWindow();
        window.Activate();
        window.Open(Environment.GetCommandLineArgs()[1..].Select(Path.GetFullPath).ToArray());
    }
}
