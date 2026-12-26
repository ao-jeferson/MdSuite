using System.Runtime.InteropServices;
using System.Text.Json;

namespace MdSuite;

/// <summary>The Rust engine, from crates/mdsuite-ffi.</summary>
internal static unsafe partial class Engine
{
    [LibraryImport("mdsuite_ffi")]
    private static partial byte* mdsuite_parse(byte* input, nuint length);

    [LibraryImport("mdsuite_ffi")]
    private static partial void mdsuite_free(byte* json);

    public static List<Block> Parse(byte[] input)
    {
        byte* json;
        fixed (byte* start = input)
        {
            json = mdsuite_parse(start, (nuint)input.Length);
        }
        if (json == null)
        {
            throw new InvalidDataException();
        }
        try
        {
            var text = MemoryMarshal.CreateReadOnlySpanFromNullTerminated(json);
            // The depth of a document is limited by the engine, not here.
            var reader = new Utf8JsonReader(text, new JsonReaderOptions { MaxDepth = 4096 });
            using var document = JsonDocument.ParseValue(ref reader);
            return Read.Blocks(document.RootElement.GetProperty("blocks"));
        }
        finally
        {
            mdsuite_free(json);
        }
    }
}

// The document tree. It mirrors crates/mdsuite-engine/src/document.rs.

internal abstract record Block;
internal sealed record Heading(int Level, string Id, List<Inline> Content) : Block;
internal sealed record Paragraph(List<Inline> Content) : Block;
internal sealed record Code(List<Token> Tokens) : Block;
internal sealed record Quote(string? Alert, List<Block> Blocks) : Block;
internal sealed record ItemList(ulong? Start, List<Item> Items) : Block;
internal sealed record Table(List<string> Align, List<List<List<Inline>>> Rows) : Block;
internal sealed record Footnote(string Label, List<Block> Blocks) : Block;
internal sealed record Rule : Block;

internal sealed record Item(bool? Checked, List<Block> Blocks);
internal sealed record Token(string? Kind, string Text);

internal abstract record Inline;
internal sealed record TextRun(string Text, Style Style, string? Link) : Inline;
internal sealed record Picture(string Url, string Alt) : Inline;
internal sealed record LineBreak : Inline;

internal readonly record struct Style(
    bool Strong, bool Emphasis, bool Strikethrough, bool Code, bool Highlight, AuthorColor? Color);

internal readonly record struct AuthorColor(uint Light, uint Dark);

/// <summary>One row on screen. Lists and quotes are flat, so a long one stays fast.</summary>
internal sealed record Row(Block Block)
{
    public int Depth { get; init; }
    public string? Marker { get; init; }
    /// <summary>The alert, or an empty text, of each quote around the row.</summary>
    public string[] Quotes { get; init; } = [];
    /// <summary>The title of an alert.</summary>
    public string? Alert { get; init; }

    public static List<Row> Flatten(List<Block> blocks)
    {
        var rows = new List<Row>();
        Add(rows, blocks, new Row(new Rule()));
        return rows;
    }

    private static void Add(List<Row> rows, IEnumerable<Block> blocks, Row place)
    {
        foreach (var block in blocks)
        {
            switch (block)
            {
                case Quote quote:
                    var inside = place with { Quotes = [.. place.Quotes, quote.Alert ?? ""] };
                    if (quote.Alert is not null)
                    {
                        rows.Add(inside with { Block = new Paragraph([]), Alert = quote.Alert });
                    }
                    Add(rows, quote.Blocks, inside);
                    break;
                case ItemList list:
                    foreach (var (index, item) in list.Items.Index())
                    {
                        var marker = item.Checked switch
                        {
                            true => "☑",
                            false => "☐",
                            null when list.Start is ulong start => $"{start + (ulong)index}.",
                            null => "•",
                        };
                        AddItem(rows, marker, item.Blocks, place);
                    }
                    break;
                case Footnote footnote:
                    AddItem(rows, footnote.Label + ".", footnote.Blocks, place);
                    break;
                default:
                    rows.Add(place with { Block = block });
                    break;
            }
        }
    }

    /// <summary>The marker goes on the first row of the item.</summary>
    private static void AddItem(List<Row> rows, string marker, List<Block> blocks, Row place)
    {
        var inside = place with { Depth = place.Depth + 1 };
        if (blocks.FirstOrDefault() is Paragraph first)
        {
            rows.Add(inside with { Block = first, Marker = marker });
            Add(rows, blocks.Skip(1), inside);
        }
        else
        {
            rows.Add(inside with { Block = new Paragraph([]), Marker = marker });
            Add(rows, blocks, inside);
        }
    }
}

internal static class Read
{
    public static string PlainText(this List<Inline> content) => string.Concat(content.Select(inline => inline switch
    {
        TextRun run => run.Text,
        Picture picture => picture.Alt,
        _ => " ",
    }));

    public static List<Block> Blocks(JsonElement json) => Items(json, Block);

    private static List<T> Items<T>(JsonElement json, Func<JsonElement, T> read) =>
        json.EnumerateArray().Select(read).ToList();

    private static List<Inline> Inlines(JsonElement json) => Items(json, Inline);

    private static List<Token> Tokens(JsonElement json) =>
        Items(json, token => new Token(Text(token, "kind"), Text(token, "text")!));

    private static string? Text(JsonElement json, string name) => json.GetProperty(name).GetString();

    private static Block Block(JsonElement json)
    {
        json.TryGetProperty("value", out var value);
        return Text(json, "type") switch
        {
            "heading" => new Heading(
                value.GetProperty("level").GetInt32(), Text(value, "id")!, Inlines(value.GetProperty("content"))),
            "paragraph" => new Paragraph(Inlines(value)),
            "code" => new Code(Tokens(value.GetProperty("tokens"))),
            "html" => new Code(Tokens(value)),
            "quote" => new Quote(Text(value, "alert"), Blocks(value.GetProperty("blocks"))),
            "footnote" => new Footnote(Text(value, "label")!, Blocks(value.GetProperty("blocks"))),
            "list" => new ItemList(
                value.GetProperty("start") is { ValueKind: JsonValueKind.Number } start ? start.GetUInt64() : null,
                Items(value.GetProperty("items"), Item)),
            "table" => new Table(
                Items(value.GetProperty("align"), align => align.GetString()!),
                [
                    Items(value.GetProperty("header"), Inlines),
                    .. value.GetProperty("rows").EnumerateArray().Select(row => Items(row, Inlines)),
                ]),
            "rule" => new Rule(),
            var type => throw new InvalidDataException(type),
        };
    }

    private static Item Item(JsonElement json)
    {
        var state = json.GetProperty("checked");
        bool? isChecked = state.ValueKind == JsonValueKind.Null ? null : state.GetBoolean();
        return new Item(isChecked, Blocks(json.GetProperty("blocks")));
    }

    private static Inline Inline(JsonElement json)
    {
        json.TryGetProperty("value", out var value);
        switch (Text(json, "type"))
        {
            case "image":
                return new Picture(Text(value, "url")!, Text(value, "alt")!);
            case "text":
                var style = value.GetProperty("style");
                bool Is(string name) => style.GetProperty(name).GetBoolean();
                var color = style.GetProperty("color");
                AuthorColor? author = color.ValueKind == JsonValueKind.Null
                    ? null
                    : new AuthorColor(color.GetProperty("light").GetUInt32(), color.GetProperty("dark").GetUInt32());
                return new TextRun(
                    Text(value, "text")!,
                    new Style(
                        Is("strong"), Is("emphasis"), Is("strikethrough"), Is("code"), Is("highlight"), author),
                    Text(value, "link"));
            default:
                return new LineBreak();
        }
    }
}
