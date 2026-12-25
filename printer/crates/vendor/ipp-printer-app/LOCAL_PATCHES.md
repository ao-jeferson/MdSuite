# Local upstream patch

Upstream: [`ipp-printer-app` 0.10.0](https://crates.io/crates/ipp-printer-app/0.10.0), MIT license (see `LICENSE-MIT`).

The upstream attribute builder defaults every printer to PWG Raster and advertises IPP Everywhere even when a consumer overrides `document_formats`. This product accepts PDF/text/Markdown but does not decode raster. The local patch therefore:

- selects the first consumer-advertised MIME type as `document-format-default`;
- emits IPP Everywhere/PWG Raster attributes only when the consumer advertises PWG Raster;
- passes the client's `job-name` to the print callback, so the saved file can suggest the document title.

Keep this patch small and compare it with each upstream update. Remove it when an upstream release supports consumer-selected default formats and conditional raster capability reporting.
