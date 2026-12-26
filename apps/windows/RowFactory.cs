using Microsoft.UI.Text;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Automation.Peers;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Documents;
using Microsoft.UI.Xaml.Media;
using Microsoft.UI.Xaml.Media.Imaging;
using Windows.UI.Text;
using TextParagraph = Microsoft.UI.Xaml.Documents.Paragraph;

namespace MdSuite;

/// <summary>Draws the rows of a document. The list asks only for the visible ones.</summary>
internal sealed partial class RowFactory(Theme theme, string folder, Action<string> follow) : IElementFactory
{
    private const double Indent = 28;
    private const double MaxCellWidth = 320;
    private static readonly double[] HeadingSizes = [30, 24, 20, 17.5, 16, 15];
    private static readonly FontFamily Mono = new("Cascadia Mono, Consolas");

    public UIElement GetElement(ElementFactoryGetArgs args) => Draw((Row)args.Data);

    public void RecycleElement(ElementFactoryRecycleArgs args)
    {
    }

    private Grid Draw(Row row)
    {
        var grid = new Grid();
        void Add(FrameworkElement element, GridLength width)
        {
            Grid.SetColumn(element, grid.ColumnDefinitions.Count);
            grid.ColumnDefinitions.Add(new ColumnDefinition { Width = width });
            grid.Children.Add(element);
        }
        foreach (var alert in row.Quotes)
        {
            var bar = new Border { Background = Theme.Solid(theme.Alert(alert)), Width = 4 };
            bar.Margin = new Thickness(0, 0, 16, 0);
            Add(bar, GridLength.Auto);
        }
        if (row.Depth > 0)
        {
            var marker = new TextBlock
            {
                Text = row.Marker ?? "",
                FontSize = 16,
                LineHeight = 25,
                Foreground = Theme.Solid(theme.Muted),
                MinWidth = Indent,
                Margin = new Thickness((row.Depth - 1) * Indent, 3, 0, 0),
                Padding = new Thickness(0, 0, 8, 0),
            };
            Add(marker, GridLength.Auto);
        }
        Add(Draw(row.Block, row), new GridLength(1, GridUnitType.Star));
        return grid;
    }

    private FrameworkElement Draw(Block block, Row row)
    {
        switch (block)
        {
            case Heading heading:
                var title = Text(heading.Content, HeadingSizes[Math.Clamp(heading.Level, 1, 6) - 1]);
                title.FontWeight = FontWeights.Bold;
                title.Foreground = Theme.Solid(theme.Heading(heading.Level));
                title.Margin = new Thickness(0, heading.Level < 3 ? 20 : 14, 0, 8);
                AutomationProperties.SetHeadingLevel(
                    title, (AutomationHeadingLevel)((int)AutomationHeadingLevel.Level1 + heading.Level - 1));
                return title;
            case Paragraph when row.Alert is string alert:
                return new TextBlock
                {
                    Text = Strings.Alert(alert),
                    FontSize = 16,
                    FontWeight = FontWeights.Bold,
                    Foreground = Theme.Solid(theme.Alert(alert)),
                    Margin = new Thickness(0, 5, 0, 5),
                };
            case Paragraph paragraph:
                var body = DrawParagraph(paragraph.Content);
                body.Margin = new Thickness(0, row.Depth > 0 ? 3 : 6, 0, row.Depth > 0 ? 3 : 6);
                return body;
            case Code code:
                return DrawCode(code);
            case Table table:
                return DrawTable(table);
            default:
                return new Border { Height = 1, Background = theme.Line, Margin = new Thickness(0, 16, 0, 16) };
        }
    }

    /// <summary>Pictures go on their own line, between the stretches of text.</summary>
    private FrameworkElement DrawParagraph(List<Inline> content)
    {
        var parts = new List<FrameworkElement>();
        var text = new List<Inline>();
        foreach (var inline in content)
        {
            if (inline is Picture picture && DrawPicture(picture) is Image image)
            {
                if (text.Count > 0)
                {
                    parts.Add(Text(text, 16));
                    text = [];
                }
                parts.Add(image);
            }
            else
            {
                text.Add(inline);
            }
        }
        if (text.Count > 0 || parts.Count == 0)
        {
            parts.Add(Text(text, 16));
        }
        if (parts.Count == 1)
        {
            return parts[0];
        }
        var panel = new StackPanel { Spacing = 6 };
        parts.ForEach(panel.Children.Add);
        return panel;
    }

    /// <summary>A local picture. Remote ones are never fetched.</summary>
    private Image? DrawPicture(Picture picture)
    {
        if (Links.LocalPath(picture.Url, folder) is not string path || !File.Exists(path))
        {
            return null;
        }
        var bitmap = new BitmapImage();
        var image = new Image
        {
            Source = bitmap,
            Stretch = Stretch.Uniform,
            HorizontalAlignment = HorizontalAlignment.Left,
        };
        // Never larger than it is.
        bitmap.ImageOpened += (_, _) => image.MaxWidth = bitmap.PixelWidth;
        bitmap.UriSource = new Uri(path);
        AutomationProperties.SetName(image, picture.Alt);
        return image;
    }

    private Border DrawCode(Code code)
    {
        var paragraph = new TextParagraph();
        foreach (var (index, token) in code.Tokens.Index())
        {
            var run = new Run
            {
                Text = index == code.Tokens.Count - 1 ? token.Text.TrimEnd('\n') : token.Text,
            };
            if (theme.Token(token.Kind) is uint color)
            {
                run.Foreground = Theme.Solid(color);
            }
            paragraph.Inlines.Add(run);
        }
        var text = new RichTextBlock { FontFamily = Mono, FontSize = 13.5, TextWrapping = TextWrapping.NoWrap };
        text.Blocks.Add(paragraph);
        return new Border
        {
            Background = theme.Fill,
            CornerRadius = new CornerRadius(6),
            Margin = new Thickness(0, 6, 0, 6),
            Child = new ScrollViewer
            {
                Content = text,
                Padding = new Thickness(12, 10, 12, 10),
                HorizontalScrollBarVisibility = ScrollBarVisibility.Auto,
                HorizontalScrollMode = ScrollMode.Auto,
                VerticalScrollBarVisibility = ScrollBarVisibility.Disabled,
                VerticalScrollMode = ScrollMode.Disabled,
            },
        };
    }

    private ScrollViewer DrawTable(Table table)
    {
        var grid = new Grid
        {
            BorderBrush = theme.Line,
            BorderThickness = new Thickness(1, 1, 0, 0),
            HorizontalAlignment = HorizontalAlignment.Left,
        };
        foreach (var _ in table.Rows[0])
        {
            grid.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
        }
        foreach (var (y, cells) in table.Rows.Index())
        {
            grid.RowDefinitions.Add(new RowDefinition { Height = GridLength.Auto });
            foreach (var (x, cell) in cells.Index())
            {
                var text = Text(cell, 15);
                text.MaxWidth = MaxCellWidth;
                text.TextAlignment = table.Align.ElementAtOrDefault(x) switch
                {
                    "center" => TextAlignment.Center,
                    "right" => TextAlignment.Right,
                    _ => TextAlignment.Left,
                };
                var border = new Border
                {
                    BorderBrush = theme.Line,
                    BorderThickness = new Thickness(0, 0, 1, 1),
                    Padding = new Thickness(12, 6, 12, 6),
                    Child = text,
                };
                if (y == 0)
                {
                    text.FontWeight = FontWeights.SemiBold;
                    border.Background = theme.Fill;
                }
                Grid.SetRow(border, y);
                Grid.SetColumn(border, x);
                grid.Children.Add(border);
            }
        }
        return new ScrollViewer
        {
            Content = grid,
            Margin = new Thickness(0, 8, 0, 8),
            HorizontalScrollBarVisibility = ScrollBarVisibility.Auto,
            HorizontalScrollMode = ScrollMode.Auto,
            VerticalScrollBarVisibility = ScrollBarVisibility.Disabled,
            VerticalScrollMode = ScrollMode.Disabled,
        };
    }

    private RichTextBlock Text(List<Inline> content, double size)
    {
        var text = new RichTextBlock { FontSize = size, LineHeight = Math.Round(size * 1.5) };
        var paragraph = new TextParagraph();
        var position = 0;
        foreach (var inline in content)
        {
            switch (inline)
            {
                case LineBreak:
                    paragraph.Inlines.Add(new Microsoft.UI.Xaml.Documents.LineBreak());
                    position++;
                    break;
                case Picture picture:
                    var alt = picture.Alt.Length > 0 ? picture.Alt : picture.Url;
                    paragraph.Inlines.Add(new Run
                    {
                        Text = alt,
                        FontStyle = FontStyle.Italic,
                        Foreground = Theme.Solid(theme.Muted),
                    });
                    position += alt.Length;
                    break;
                case TextRun run:
                    var piece = Styled(run);
                    if (run.Link is string link)
                    {
                        var hyperlink = new Hyperlink { Foreground = Theme.Solid(theme.Link) };
                        hyperlink.Inlines.Add(piece);
                        hyperlink.Click += (_, _) => follow(link);
                        paragraph.Inlines.Add(hyperlink);
                    }
                    else
                    {
                        paragraph.Inlines.Add(piece);
                    }
                    if (run.Style.Highlight || run.Style.Code)
                    {
                        var marker = new TextHighlighter
                        {
                            Background = run.Style.Highlight ? Theme.Solid(theme.Highlight) : theme.Fill,
                            Foreground = piece.Foreground,
                        };
                        marker.Ranges.Add(new TextRange(position, run.Text.Length));
                        text.TextHighlighters.Add(marker);
                    }
                    position += run.Text.Length;
                    break;
            }
        }
        text.Blocks.Add(paragraph);
        return text;
    }

    private Run Styled(TextRun source)
    {
        var style = source.Style;
        var run = new Run { Text = source.Text };
        if (style.Strong)
        {
            run.FontWeight = FontWeights.Bold;
        }
        if (style.Emphasis)
        {
            run.FontStyle = FontStyle.Italic;
        }
        if (style.Strikethrough)
        {
            run.TextDecorations = TextDecorations.Strikethrough;
        }
        if (style.Code)
        {
            run.FontFamily = Mono;
        }
        if (style.Color is AuthorColor color)
        {
            run.Foreground = Theme.Solid(theme.Author(color));
        }
        else if (style.Code)
        {
            run.Foreground = Theme.Solid(theme.InlineCode);
        }
        else if (style.Highlight)
        {
            run.Foreground = Theme.Solid(theme.IsDark ? 0xffffffu : 0x1f1f1fu);
        }
        return run;
    }
}
