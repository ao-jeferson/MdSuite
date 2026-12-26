using Microsoft.UI.Xaml.Media;
using Windows.UI;

namespace MdSuite;

/// <summary>
/// Colors of a document. The same values are in crates/mdsuite-desktop/src/theme.rs.
/// </summary>
internal sealed class Theme
{
    public required bool IsDark { get; init; }
    public required uint[] Headings { private get; init; }
    public required uint InlineCode { get; init; }
    public required uint Highlight { get; init; }
    public required uint Link { get; init; }
    public required uint Muted { get; init; }
    public required Dictionary<string, uint> Alerts { private get; init; }
    public required Dictionary<string, uint> Tokens { private get; init; }

    /// <summary>Behind code and the first row of a table.</summary>
    public Brush Fill => new SolidColorBrush(IsDark ? Color.FromArgb(20, 255, 255, 255) : Color.FromArgb(13, 0, 0, 0));
    public Brush Line => new SolidColorBrush(IsDark ? Color.FromArgb(56, 255, 255, 255) : Color.FromArgb(46, 0, 0, 0));

    public uint Heading(int level) => Headings[Math.Clamp(level, 1, 3) - 1];
    public uint Alert(string name) => Alerts.GetValueOrDefault(name, Muted);
    public uint? Token(string? kind) => kind is not null && Tokens.TryGetValue(kind, out var color) ? color : null;
    public uint Author(AuthorColor color) => IsDark ? color.Dark : color.Light;

    public static Brush Solid(uint rgb) =>
        new SolidColorBrush(Color.FromArgb(255, (byte)(rgb >> 16), (byte)(rgb >> 8), (byte)rgb));

    public static readonly Theme Light = new()
    {
        IsDark = false,
        Headings = [0x0550ae, 0x0f766e, 0x8250df],
        InlineCode = 0xb3256b,
        Highlight = 0xfff1a3,
        Link = 0x0969da,
        Muted = 0x59636e,
        Alerts = new()
        {
            ["note"] = 0x0969da,
            ["tip"] = 0x1a7f37,
            ["important"] = 0x8250df,
            ["warning"] = 0x9a6700,
            ["caution"] = 0xd1242f,
        },
        Tokens = new()
        {
            ["keyword"] = 0xcf222e,
            ["string"] = 0x0a5080,
            ["comment"] = 0x59636e,
            ["number"] = 0x0550ae,
            ["type"] = 0x953800,
            ["function"] = 0x8250df,
            ["property"] = 0x116329,
            ["added"] = 0x1a7f37,
            ["removed"] = 0xd1242f,
        },
    };

    public static readonly Theme Dark = new()
    {
        IsDark = true,
        Headings = [0x79c0ff, 0x5eead4, 0xd2a8ff],
        InlineCode = 0xf2a2c8,
        Highlight = 0x5c4a00,
        Link = 0x4493f8,
        Muted = 0x9198a1,
        Alerts = new()
        {
            ["note"] = 0x4493f8,
            ["tip"] = 0x3fb950,
            ["important"] = 0xab7df8,
            ["warning"] = 0xd29922,
            ["caution"] = 0xf85149,
        },
        Tokens = new()
        {
            ["keyword"] = 0xff7b72,
            ["string"] = 0xa5d6ff,
            ["comment"] = 0x9198a1,
            ["number"] = 0x79c0ff,
            ["type"] = 0xffa657,
            ["function"] = 0xd2a8ff,
            ["property"] = 0x7ee787,
            ["added"] = 0x3fb950,
            ["removed"] = 0xf85149,
        },
    };
}
