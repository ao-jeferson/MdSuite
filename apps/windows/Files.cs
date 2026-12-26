namespace MdSuite;

/// <summary>The Markdown files of a folder, without the folders that have none.</summary>
internal sealed class Folder(string name)
{
    /// <summary>Folders that hold installed packages or build output, not documents.</summary>
    private static readonly HashSet<string> Skipped = ["node_modules", "target", "__pycache__"];
    private const int MaxDepth = 64;
    private const int MaxFiles = 20_000;

    public string Name { get; } = name;
    public List<Folder> Folders { get; } = [];
    public List<string> Files { get; } = [];

    /// <summary>The README nearest the top, or else the first file in the list.</summary>
    public string? First =>
        Files.Find(file => Path.GetFileName(file).StartsWith("readme.", StringComparison.OrdinalIgnoreCase))
        ?? Files.FirstOrDefault()
        ?? Folders.Select(folder => folder.First).FirstOrDefault(file => file is not null);

    public IEnumerable<string> Find(string filter) =>
        Folders.SelectMany(folder => folder.Find(filter)).Concat(Files.Where(
            file => Path.GetFileName(file).Contains(filter, StringComparison.CurrentCultureIgnoreCase)));

    /// <summary>Look for documents in a mix of folders and files.</summary>
    public static (Folder Tree, bool Truncated) Scan(IEnumerable<string> sources)
    {
        var tree = new Folder("");
        var left = MaxFiles;
        foreach (var source in sources)
        {
            if (Directory.Exists(source))
            {
                tree.Folders.Add(Scan(new DirectoryInfo(source), 0, ref left));
            }
            else if (Links.IsMarkdown(source))
            {
                tree.Files.Add(source);
            }
        }
        tree.Folders.RemoveAll(folder => folder.First is null);
        return (tree, left == 0);
    }

    /// <summary>
    /// Unreadable folders are skipped, and links to folders are not followed, so
    /// a loop cannot trap the scan.
    /// </summary>
    private static Folder Scan(DirectoryInfo directory, int depth, ref int left)
    {
        var folder = new Folder(directory.Name);
        var options = new EnumerationOptions
        {
            AttributesToSkip = FileAttributes.Hidden | FileAttributes.System | FileAttributes.ReparsePoint,
        };
        List<FileSystemInfo> entries;
        try
        {
            entries = [.. directory.EnumerateFileSystemInfos("*", options)
                .Where(entry => !entry.Name.StartsWith('.'))
                .OrderBy(entry => entry.Name, StringComparer.CurrentCultureIgnoreCase)];
        }
        catch (Exception error) when (error is IOException or UnauthorizedAccessException)
        {
            return folder;
        }
        foreach (var file in entries.OfType<FileInfo>().Where(file => Links.IsMarkdown(file.Name)))
        {
            if (left == 0)
            {
                return folder;
            }
            left--;
            folder.Files.Add(file.FullName);
        }
        foreach (var child in entries.OfType<DirectoryInfo>())
        {
            if (left == 0 || depth >= MaxDepth || Skipped.Contains(child.Name))
            {
                continue;
            }
            var found = Scan(child, depth + 1, ref left);
            if (found.First is not null)
            {
                folder.Folders.Add(found);
            }
        }
        return folder;
    }
}

/// <summary>What clicking a link in a document should do.</summary>
internal abstract record Target
{
    public sealed record Web(Uri Address) : Target;
    public sealed record Section(string Id) : Target;
    public sealed record Document(string Path, string? Heading) : Target;
    /// <summary>
    /// Anything else, such as a program or an unknown URL scheme. A document must
    /// never be able to launch one.
    /// </summary>
    public sealed record Unsupported : Target;
}

/// <summary>The same rules as crates/mdsuite-desktop/src/links.rs.</summary>
internal static class Links
{
    private static readonly string[] Schemes = ["http://", "https://", "mailto:"];
    public static readonly string[] Extensions = [".md", ".markdown", ".mdown", ".mkd", ".mkdn"];

    public static bool IsMarkdown(string path) =>
        Extensions.Contains(Path.GetExtension(path), StringComparer.OrdinalIgnoreCase);

    public static Target Resolve(string url, string folder)
    {
        if (Schemes.Any(scheme => url.StartsWith(scheme, StringComparison.OrdinalIgnoreCase)))
        {
            return Uri.TryCreate(url, UriKind.Absolute, out var address)
                ? new Target.Web(address)
                : new Target.Unsupported();
        }
        var parts = url.Split('#', 2);
        var section = parts.Length > 1 ? Uri.UnescapeDataString(parts[1]) : null;
        if (parts[0].Length == 0 && section is not null)
        {
            return new Target.Section(section);
        }
        return LocalPath(parts[0], folder) is string path && IsMarkdown(path)
            ? new Target.Document(path, section)
            : new Target.Unsupported();
    }

    /// <summary>
    /// Null for other schemes and for network shares, which would make Windows
    /// contact a server chosen by the document.
    /// </summary>
    public static string? LocalPath(string url, string folder)
    {
        var path = Uri.UnescapeDataString(url);
        var colon = path.IndexOf(':');
        var hasScheme = colon > 1
            && path[..colon].All(c => char.IsAsciiLetterOrDigit(c) || c is '+' or '-' or '.');
        var isShare = path.Length > 1 && path[0] is '/' or '\\' && path[1] is '/' or '\\';
        if (path.Length == 0 || hasScheme || isShare || path.Contains('\0'))
        {
            return null;
        }
        try
        {
            return Path.GetFullPath(Path.Combine(folder, path));
        }
        catch (Exception error) when (error is ArgumentException or IOException or NotSupportedException)
        {
            return null;
        }
    }
}
