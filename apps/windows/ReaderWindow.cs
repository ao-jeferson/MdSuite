using Microsoft.UI;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Controls.Primitives;
using Microsoft.UI.Xaml.Input;
using Microsoft.UI.Xaml.Media;
using Microsoft.Windows.Storage.Pickers;
using Windows.ApplicationModel.DataTransfer;
using Windows.Graphics;
using Windows.Storage;
using Windows.System;
using DispatcherQueueTimer = Microsoft.UI.Dispatching.DispatcherQueueTimer;

namespace MdSuite;

internal sealed partial class ReaderWindow : Window
{
    private const string AppName = "MdSuite Reader";
    private const long MaxFileBytes = 64L * 1024 * 1024;
    private const double TextWidth = 820;

    private sealed record OpenFile(string Path, DateTime Modified, List<Row> Rows)
    {
        public string Folder => System.IO.Path.GetDirectoryName(Path) ?? "";
    }

    /// <summary>What a row of a side list shows and stands for.</summary>
    private sealed record Entry(string Name, object Value)
    {
        public override string ToString() => Name;
    }

    private readonly Grid root = new();
    private readonly SplitView filesPane;
    private readonly SplitView outlinePane;
    private readonly TreeView files = new() { SelectionMode = TreeViewSelectionMode.Single, CanDragItems = false };
    private readonly TextBox filter = new() { PlaceholderText = Strings.Filter };
    private readonly TextBlock status = new() { TextWrapping = TextWrapping.Wrap, Visibility = Visibility.Collapsed };
    private readonly ListView outline = new() { SelectionMode = ListViewSelectionMode.None, IsItemClickEnabled = true };
    private readonly ItemsRepeater rows = new() { MaxWidth = TextWidth, Margin = new Thickness(28, 8, 28, 56) };
    private readonly ScrollViewer page;
    private readonly StackPanel welcome;
    private readonly InfoBar message = new() { Severity = InfoBarSeverity.Warning };
    private readonly AppBarToggleButton filesButton = Toggle(Symbol.AllApps, Strings.Files);
    private readonly AppBarToggleButton outlineButton = Toggle(Symbol.List, Strings.Outline);
    private readonly DispatcherQueueTimer reload;

    private OpenFile? open;
    private Folder? library;
    /// <summary>Counts scans, so the result of an old one is dropped.</summary>
    private int scan;

    public ReaderWindow()
    {
        Title = AppName;
        SystemBackdrop = new MicaBackdrop();
        AppWindow.Resize(new SizeInt32(1180, 820));

        page = new ScrollViewer
        {
            Content = rows,
            Visibility = Visibility.Collapsed,
            Background = (Brush)Application.Current.Resources["LayerFillColorDefaultBrush"],
        };
        welcome = new StackPanel
        {
            Spacing = 8,
            HorizontalAlignment = HorizontalAlignment.Center,
            VerticalAlignment = VerticalAlignment.Center,
            Children =
            {
                new TextBlock { Text = Strings.Welcome, FontSize = 26, TextAlignment = TextAlignment.Center },
                new TextBlock
                {
                    Text = Strings.WelcomeHint,
                    TextAlignment = TextAlignment.Center,
                    TextWrapping = TextWrapping.Wrap,
                },
            },
        };
        outlinePane = Pane(outline, SplitViewPanePlacement.Right, new Grid { Children = { welcome, page } });
        filesPane = Pane(FilesPanel(), SplitViewPanePlacement.Left, outlinePane);

        root.RowDefinitions.Add(new RowDefinition { Height = GridLength.Auto });
        root.RowDefinitions.Add(new RowDefinition { Height = GridLength.Auto });
        root.RowDefinitions.Add(new RowDefinition());
        foreach (var (index, element) in new FrameworkElement[] { Toolbar(), message, filesPane }.Index())
        {
            Grid.SetRow(element, index);
            root.Children.Add(element);
        }
        Content = root;

        root.AllowDrop = true;
        root.DragOver += (_, drag) =>
        {
            if (drag.DataView.Contains(StandardDataFormats.StorageItems))
            {
                drag.AcceptedOperation = DataPackageOperation.Copy;
            }
        };
        root.Drop += async (_, drop) =>
        {
            if (drop.DataView.Contains(StandardDataFormats.StorageItems))
            {
                var items = await drop.DataView.GetStorageItemsAsync();
                Open([.. items.Select(item => item.Path).Where(path => path.Length > 0)]);
            }
        };
        root.ActualThemeChanged += (_, _) => Draw(keepPosition: true);
        root.SizeChanged += (_, size) =>
        {
            // In a narrow window the side panes float over the text.
            var mode = size.NewSize.Width < 860 ? SplitViewDisplayMode.Overlay : SplitViewDisplayMode.Inline;
            filesPane.DisplayMode = outlinePane.DisplayMode = mode;
        };
        outline.ItemClick += (_, click) => GoTo((int)((Entry)click.ClickedItem).Value);

        reload = DispatcherQueue.CreateTimer();
        reload.Interval = TimeSpan.FromSeconds(1);
        reload.Tick += (_, _) => ReloadIfChanged();
        reload.Start();
        Closed += (_, _) => reload.Stop();
    }

    private static AppBarToggleButton Toggle(Symbol icon, string text) => new()
    {
        Icon = new SymbolIcon(icon),
        Label = text,
        Visibility = Visibility.Collapsed,
    };

    private static SplitView Pane(UIElement side, SplitViewPanePlacement placement, UIElement content) => new()
    {
        Pane = side,
        PanePlacement = placement,
        OpenPaneLength = 270,
        DisplayMode = SplitViewDisplayMode.Inline,
        PaneBackground = new SolidColorBrush(Colors.Transparent),
        Content = content,
    };

    private CommandBar Toolbar()
    {
        AppBarButton Button(IconElement icon, string text, Action action, VirtualKeyModifiers? modifiers = null)
        {
            var button = new AppBarButton { Icon = icon, Label = text };
            button.Click += (_, _) => action();
            if (modifiers is VirtualKeyModifiers keys)
            {
                button.KeyboardAccelerators.Add(new KeyboardAccelerator { Key = VirtualKey.O, Modifiers = keys });
            }
            return button;
        }
        filesButton.Click += (_, _) => filesPane.IsPaneOpen = filesButton.IsChecked == true;
        outlineButton.Click += (_, _) => outlinePane.IsPaneOpen = outlineButton.IsChecked == true;
        filesPane.PaneClosed += (_, _) => filesButton.IsChecked = false;
        outlinePane.PaneClosed += (_, _) => outlineButton.IsChecked = false;
        var bar = new CommandBar { DefaultLabelPosition = CommandBarDefaultLabelPosition.Right };
        bar.PrimaryCommands.Add(filesButton);
        bar.PrimaryCommands.Add(Button(
            new SymbolIcon(Symbol.OpenFile), Strings.Open, PickFile, VirtualKeyModifiers.Control));
        bar.PrimaryCommands.Add(Button(
            new SymbolIcon(Symbol.Folder),
            Strings.OpenFolder,
            PickFolder,
            VirtualKeyModifiers.Control | VirtualKeyModifiers.Shift));
        bar.PrimaryCommands.Add(outlineButton);
        bar.SecondaryCommands.Add(Button(new FontIcon { Glyph = "\uE793" }, Strings.Theme, () =>
            root.RequestedTheme = root.ActualTheme == ElementTheme.Dark ? ElementTheme.Light : ElementTheme.Dark));
        return bar;
    }

    private Grid FilesPanel()
    {
        var panel = new Grid { Padding = new Thickness(8), RowSpacing = 8 };
        panel.RowDefinitions.Add(new RowDefinition { Height = GridLength.Auto });
        panel.RowDefinitions.Add(new RowDefinition { Height = GridLength.Auto });
        panel.RowDefinitions.Add(new RowDefinition());
        foreach (var (index, element) in new FrameworkElement[] { filter, status, files }.Index())
        {
            Grid.SetRow(element, index);
            panel.Children.Add(element);
        }
        AutomationProperties.SetName(files, Strings.Files);
        filter.TextChanged += (_, _) => FillFiles();
        files.ItemInvoked += (_, invoked) =>
        {
            var node = (TreeViewNode)invoked.InvokedItem;
            if (((Entry)node.Content).Value is string path)
            {
                OpenPath(path, null);
            }
            else
            {
                node.IsExpanded = !node.IsExpanded;
            }
        };
        // Rows of a folder are made when it is opened.
        files.Expanding += (_, expanding) =>
        {
            var node = expanding.Node;
            if (node.HasUnrealizedChildren && ((Entry)node.Content).Value is Folder folder)
            {
                Fill(node.Children, folder);
                node.HasUnrealizedChildren = false;
            }
        };
        return panel;
    }

    private static void Fill(IList<TreeViewNode> nodes, Folder folder)
    {
        foreach (var child in folder.Folders)
        {
            nodes.Add(new TreeViewNode { Content = new Entry(child.Name, child), HasUnrealizedChildren = true });
        }
        foreach (var file in folder.Files)
        {
            nodes.Add(FileNode(file));
        }
    }

    private static TreeViewNode FileNode(string file) =>
        new() { Content = new Entry(System.IO.Path.GetFileName(file), file) };

    private void FillFiles()
    {
        files.RootNodes.Clear();
        if (library is null)
        {
            return;
        }
        var text = filter.Text.Trim();
        if (text.Length == 0)
        {
            Fill(files.RootNodes, library);
            if (library.Folders.Count == 1)
            {
                files.RootNodes[0].IsExpanded = true;
            }
            return;
        }
        foreach (var file in library.Find(text))
        {
            files.RootNodes.Add(FileNode(file));
        }
    }

    private async void PickFile()
    {
        var picker = new FileOpenPicker(AppWindow.Id);
        foreach (var extension in Links.Extensions)
        {
            picker.FileTypeFilter.Add(extension);
        }
        picker.FileTypeFilter.Add("*");
        if (await picker.PickSingleFileAsync() is { } file)
        {
            Open([file.Path]);
        }
    }

    private async void PickFolder()
    {
        if (await new FolderPicker(AppWindow.Id).PickSingleFolderAsync() is { } folder)
        {
            Open([folder.Path]);
        }
    }

    /// <summary>
    /// Open one file on its own, or list the documents of folders and of several
    /// files at once.
    /// </summary>
    public async void Open(string[] paths)
    {
        if (paths.Length == 0)
        {
            return;
        }
        if (paths.Length == 1 && !Directory.Exists(paths[0]))
        {
            OpenPath(paths[0], null);
            return;
        }
        var number = ++scan;
        filesButton.Visibility = Visibility.Visible;
        filesButton.IsChecked = filesPane.IsPaneOpen = true;
        ShowStatus(Strings.Scanning);
        var (tree, truncated) = await Task.Run(() => Folder.Scan(paths));
        if (number != scan)
        {
            return;
        }
        library = tree;
        filter.Text = "";
        FillFiles();
        ShowStatus(tree.First is null ? Strings.NoFiles : truncated ? Strings.Truncated : null);
        if (tree.First is string first)
        {
            OpenPath(first, null);
        }
    }

    private void ShowStatus(string? text)
    {
        status.Text = text ?? "";
        status.Visibility = text is null ? Visibility.Collapsed : Visibility.Visible;
    }

    private void OpenPath(string path, string? section)
    {
        try
        {
            open = Load(path);
        }
        catch (Exception error) when (error is IOException or UnauthorizedAccessException or InvalidDataException)
        {
            Say($"{Strings.OpenFailed} {path}: {error.Message}");
            return;
        }
        message.IsOpen = false;
        Title = $"{System.IO.Path.GetFileName(path)} – {AppName}";
        welcome.Visibility = Visibility.Collapsed;
        page.Visibility = Visibility.Visible;
        if (outlineButton.Visibility == Visibility.Collapsed)
        {
            outlineButton.Visibility = Visibility.Visible;
            outlineButton.IsChecked = outlinePane.IsPaneOpen = true;
        }
        Draw(keepPosition: false);
        if (section is not null)
        {
            GoToSection(section);
        }
    }

    private static OpenFile Load(string path)
    {
        var info = new FileInfo(path);
        if (info.Length > MaxFileBytes)
        {
            throw new IOException(Strings.TooLarge);
        }
        // Editors may keep the file open.
        using var file = new FileStream(
            path, FileMode.Open, FileAccess.Read, FileShare.ReadWrite | FileShare.Delete);
        using var bytes = new MemoryStream();
        file.CopyTo(bytes);
        return new OpenFile(path, info.LastWriteTimeUtc, Row.Flatten(Engine.Parse(bytes.ToArray())));
    }

    private void Draw(bool keepPosition)
    {
        if (open is null)
        {
            return;
        }
        var position = page.VerticalOffset;
        var theme = root.ActualTheme == ElementTheme.Dark ? Theme.Dark : Theme.Light;
        rows.ItemsSource = null;
        rows.ItemTemplate = new RowFactory(theme, open.Folder, Follow);
        rows.ItemsSource = open.Rows;
        page.UpdateLayout();
        page.ChangeView(null, keepPosition ? position : 0, null, disableAnimation: true);
        outline.ItemsSource = open.Rows.Index()
            .Where(row => row.Item.Block is Heading)
            .Select(row =>
            {
                var heading = (Heading)row.Item.Block;
                // The list has no levels, so spaces show them.
                var indent = new string('\u2003', heading.Level - 1);
                return new Entry(indent + heading.Content.PlainText(), row.Index);
            })
            .ToList();
    }

    /// <summary>Pick up edits made in another program, keeping the reading position.</summary>
    private void ReloadIfChanged()
    {
        if (open is null)
        {
            return;
        }
        try
        {
            var info = new FileInfo(open.Path);
            // A missing file is usually an editor saving; keep the last text.
            if (!info.Exists || info.LastWriteTimeUtc == open.Modified)
            {
                return;
            }
            open = Load(open.Path);
        }
        catch (Exception error) when (error is IOException or UnauthorizedAccessException or InvalidDataException)
        {
            return;
        }
        Draw(keepPosition: true);
    }

    private void GoTo(int row)
    {
        var element = rows.GetOrCreateElement(row);
        page.UpdateLayout();
        element.StartBringIntoView(new BringIntoViewOptions
        {
            AnimationDesired = false,
            VerticalAlignmentRatio = 0,
        });
    }

    private void GoToSection(string id)
    {
        var row = open?.Rows.FindIndex(row =>
            row.Block is Heading heading && heading.Id.Equals(id, StringComparison.OrdinalIgnoreCase)) ?? -1;
        if (row < 0)
        {
            Say($"{Strings.MissingSection} {id}");
        }
        else
        {
            GoTo(row);
        }
    }

    private async void Follow(string url)
    {
        if (open is null)
        {
            return;
        }
        switch (Links.Resolve(url, open.Folder))
        {
            case Target.Web web:
                await Launcher.LaunchUriAsync(web.Address);
                break;
            case Target.Section section:
                GoToSection(section.Id);
                break;
            case Target.Document document:
                OpenPath(document.Path, document.Heading);
                break;
            default:
                Say($"{Strings.UnsupportedLink} {url}");
                break;
        }
    }

    private void Say(string text)
    {
        message.Message = text;
        message.IsOpen = true;
    }
}
