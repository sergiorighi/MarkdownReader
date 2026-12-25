use crate::config::Config;
use pulldown_cmark::{html, Event, Options, Parser, Tag};
use std::path::Path;

const PRISM_JS: &str = include_str!("prism.js");
const APP_VERSION: &str = env!("CARGO_PKG_VERSION");
const THIRD_PARTY_NOTICES: &str = include_str!("../THIRD_PARTY_NOTICES.md");

pub fn render_markdown_body(markdown_content: &str, base_dir: Option<&Path>) -> String {
    let mut options = Options::empty();
    options.insert(Options::ENABLE_TABLES);
    options.insert(Options::ENABLE_FOOTNOTES);
    options.insert(Options::ENABLE_STRIKETHROUGH);
    options.insert(Options::ENABLE_TASKLISTS);
    options.insert(Options::ENABLE_HEADING_ATTRIBUTES);

    let parser = Parser::new_ext(markdown_content, options);

    // Untrusted HTML must remain text; Markdown itself provides the supported rich formatting.
    let events = parser.map(|event| match event {
        Event::Html(html) | Event::InlineHtml(html) => Event::Text(html),
        Event::Start(Tag::Image { link_type, dest_url, title, id }) => {
            let rewritten_url = rewrite_image_url(&dest_url, base_dir);
            Event::Start(Tag::Image {
                link_type,
                dest_url: rewritten_url.into(),
                title,
                id,
            })
        }
        Event::Start(Tag::Link { link_type, dest_url, title, id }) => {
            let safe_url = if let Some(url) = normalize_safe_web_url(&dest_url) {
                url.into()
            } else {
                "#".into()
            };
            Event::Start(Tag::Link {
                link_type,
                dest_url: safe_url,
                title,
                id,
            })
        }
        _ => event,
    });

    let mut body_html = String::with_capacity(markdown_content.len() * 2);
    html::push_html(&mut body_html, events);
    body_html
}

fn rewrite_image_url(url: &str, base_dir: Option<&Path>) -> String {
    if is_safe_remote_image_url(url) {
        return url.to_string();
    }

    if has_url_scheme(url) {
        return String::new();
    }

    if let Some(base) = base_dir {
        // Percent-decode in case Markdown link already has %20 or encoded chars
        let decoded = percent_encoding::percent_decode_str(url).decode_utf8_lossy();
        let clean_rel = decoded.split('?').next().unwrap_or(&decoded).split('#').next().unwrap_or(&decoded);

        let path = Path::new(clean_rel);
        if path.is_absolute() {
            return String::new();
        }

        let resolved = base.join(path);

        let final_path = if let Ok(canonical) = resolved.canonicalize() {
            canonical
        } else {
            resolved
        };

        let path_str = final_path.to_string_lossy().replace('\\', "/");
        let clean_path = path_str.trim_start_matches("//?/").trim_start_matches(r"\\?\");

        let Some(token) = crate::assets::register_asset(Path::new(clean_path).to_path_buf()) else {
            return String::new();
        };
        return format!("http://mdasset.localhost/{token}");
    }

    url.to_string()
}

fn has_url_scheme(url: &str) -> bool {
    url.trim_start_matches(|c: char| c.is_ascii_whitespace() || c.is_ascii_control())
        .split_once(':')
        .map(|(scheme, _)| {
            let normalized: String = scheme
                .chars()
                .filter(|c| !c.is_ascii_whitespace() && !c.is_ascii_control())
                .collect();
            let mut chars = normalized.chars();
            matches!(chars.next(), Some(first) if first.is_ascii_alphabetic())
                && chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'))
        })
        .unwrap_or(false)
}

fn normalized_scheme(url: &str) -> Option<String> {
    url.trim_start_matches(|c: char| c.is_ascii_whitespace() || c.is_ascii_control())
        .split_once(':')
        .map(|(scheme, _)| {
            scheme
                .chars()
                .filter(|c| !c.is_ascii_whitespace() && !c.is_ascii_control())
                .flat_map(char::to_lowercase)
                .collect()
        })
}

fn normalize_safe_web_url(url: &str) -> Option<String> {
    if !has_url_scheme(url) {
        return Some(url.to_string());
    }

    let scheme = normalized_scheme(url)?;
    if !matches!(scheme.as_str(), "http" | "https" | "mailto") {
        return None;
    }
    if is_mdasset_url(url) {
        return None;
    }

    let (_, remainder) = url.split_once(':')?;
    Some(format!("{scheme}:{remainder}"))
}

fn is_safe_remote_image_url(url: &str) -> bool {
    let Some(scheme) = normalized_scheme(url) else {
        return false;
    };

    match scheme.as_str() {
        "data" | "blob" => true,
        "http" | "https" => !is_mdasset_url(url),
        _ => false,
    }
}

fn is_mdasset_url(url: &str) -> bool {
    let normalized = url
        .trim_start_matches(|c: char| c.is_ascii_whitespace() || c.is_ascii_control())
        .to_ascii_lowercase();
    normalized.starts_with("http://mdasset.localhost")
        || normalized.starts_with("https://mdasset.localhost")
}

pub fn build_shell_html(config: &Config) -> String {
    let raw_template = r#"<!DOCTYPE html>
<html lang="en">
<head>
    <meta charset="UTF-8">
    <meta name="viewport" content="width=device-width, initial-scale=1.0">
    <meta http-equiv="Content-Security-Policy" content="default-src 'none'; img-src 'self' http://mdasset.localhost https://mdasset.localhost data: blob: https: http:; style-src 'unsafe-inline'; script-src 'unsafe-inline' http://mdasset.localhost; font-src 'self' data:; connect-src 'none'; base-uri 'none'; object-src 'none'; frame-src 'none';">
    <title>MarkdownReader</title>
    <style>
        :root {
            color-scheme: dark light;
            --font-family: __FONT_FAMILY__;
            --code-font-family: __CODE_FONT_FAMILY__;
            --font-size: __FONT_SIZE__px;
            --content-width: __CONTENT_WIDTH__px;
            --bg-color: #18181b;
            --tab-bar-bg: #111113;
            --tab-bg: #18181b;
            --tab-hover-bg: #222226;
            --tab-active-bg: #18181b;
            --tab-active-accent: #3b82f6;
            --tab-close-hover-bg: rgba(255, 255, 255, 0.18);
            --tab-close-hover-color: #ffffff;
            --text-color: #e4e4e7;
            --heading-color: #fafafa;
            --muted-color: #a1a1aa;
            --link-color: #60a5fa;
            --border-color: #27272a;
            --h2-border-color: rgba(255, 255, 255, 0.07);
            --table-border: #3f3f46;
            --table-header-bg: #222226;
            --table-even-bg: rgba(255, 255, 255, 0.025);
            --code-bg: #111113;
            --code-text: #f1f5f9;
            --code-header-bg: rgba(255, 255, 255, 0.025);
            --code-header-border: rgba(255, 255, 255, 0.05);
            --code-lang-color: #94a3b8;
            --copy-hover-bg: rgba(255, 255, 255, 0.08);
            --copy-copied-color: #4ade80;
            --copy-copied-border: rgba(74, 222, 128, 0.3);
            --inline-code-bg: rgba(255, 255, 255, 0.08);
            --inline-code-color: #f472b6;
            --blockquote-bg: rgba(59, 130, 246, 0.06);
            --blockquote-border: #3b82f6;
            --blockquote-color: #cbd5e1;
            --alert-note-color: #60a5fa;
            --alert-tip-color: #34d399;
            --alert-important-color: #c084fc;
            --alert-warning-color: #fbbf24;
            --alert-caution-color: #f87171;
            --selection-bg: #2563eb;
            --selection-color: #ffffff;
            --prism-comment: #8b949e;
            --prism-punctuation: #a1a1aa;
            --prism-property: #f472b6;
            --prism-string: #86efac;
            --prism-operator: #93c5fd;
            --prism-keyword: #60a5fa;
            --prism-function: #fde047;
            --prism-regex: #fb923c;
            --mermaid-box-fill: #222226;
            --mermaid-box-even-fill: #1c1c20;
            --mermaid-box-stroke: #3f3f46;
            --mermaid-text-fill: #e4e4e7;
            --mermaid-rel-bg: #18181b;
            --mermaid-err-badge: #f87171;
            --mermaid-err-text: #fca5a5;
            --find-bg: #27272a;
            --find-border: #3f3f46;
            --find-shadow: 0 10px 25px rgba(0, 0, 0, 0.5);
            --find-input-bg: #18181b;
            --find-btn-bg: #3f3f46;
            --find-btn-hover-bg: #52525b;
            --modal-overlay-bg: rgba(0, 0, 0, 0.70);
            --modal-bg: #1e1e22;
            --modal-border: #333338;
            --modal-shadow: 0 20px 40px rgba(0, 0, 0, 0.6);
            --modal-divider: rgba(255, 255, 255, 0.06);
            --modal-desc-color: #d4d4d8;
            --modal-meta-bg: rgba(255, 255, 255, 0.03);
            --modal-meta-border: rgba(255, 255, 255, 0.06);
            --modal-link-color: #93c5fd;
            --modal-link-hover-bg: rgba(59, 130, 246, 0.12);
            --modal-link-hover-color: #bfdbfe;
            --modal-notices-bg: #141416;
        }

        @media (prefers-color-scheme: light) {
            :root {
                --bg-color: #ffffff;
                --tab-bar-bg: #f4f4f5;
                --tab-bg: #f4f4f5;
                --tab-hover-bg: #e4e4e7;
                --tab-active-bg: #ffffff;
                --tab-active-accent: #2563eb;
                --tab-close-hover-bg: rgba(0, 0, 0, 0.10);
                --tab-close-hover-color: #18181b;
                --text-color: #27272a;
                --heading-color: #09090b;
                --muted-color: #71717a;
                --link-color: #2563eb;
                --border-color: #e4e4e7;
                --h2-border-color: #e4e4e7;
                --table-border: #d4d4d8;
                --table-header-bg: #f4f4f5;
                --table-even-bg: rgba(0, 0, 0, 0.025);
                --code-bg: #f8fafc;
                --code-text: #1e293b;
                --code-header-bg: rgba(0, 0, 0, 0.03);
                --code-header-border: rgba(0, 0, 0, 0.06);
                --code-lang-color: #64748b;
                --copy-hover-bg: rgba(0, 0, 0, 0.06);
                --copy-copied-color: #16a34a;
                --copy-copied-border: rgba(22, 163, 74, 0.35);
                --inline-code-bg: rgba(0, 0, 0, 0.06);
                --inline-code-color: #be185d;
                --blockquote-bg: rgba(37, 99, 235, 0.06);
                --blockquote-border: #2563eb;
                --blockquote-color: #3f3f46;
                --alert-note-color: #1d4ed8;
                --alert-tip-color: #047857;
                --alert-important-color: #7e22ce;
                --alert-warning-color: #b45309;
                --alert-caution-color: #b91c1c;
                --selection-bg: #2563eb;
                --selection-color: #ffffff;
                --prism-comment: #6a737d;
                --prism-punctuation: #52525b;
                --prism-property: #be185d;
                --prism-string: #15803d;
                --prism-operator: #0369a1;
                --prism-keyword: #1d4ed8;
                --prism-function: #7c3aed;
                --prism-regex: #c2410c;
                --mermaid-box-fill: #f4f4f5;
                --mermaid-box-even-fill: #ffffff;
                --mermaid-box-stroke: #d4d4d8;
                --mermaid-text-fill: #18181b;
                --mermaid-rel-bg: #ffffff;
                --mermaid-err-badge: #dc2626;
                --mermaid-err-text: #991b1b;
                --find-bg: #ffffff;
                --find-border: #d4d4d8;
                --find-shadow: 0 10px 25px rgba(0, 0, 0, 0.14);
                --find-input-bg: #f4f4f5;
                --find-btn-bg: #e4e4e7;
                --find-btn-hover-bg: #d4d4d8;
                --modal-overlay-bg: rgba(0, 0, 0, 0.40);
                --modal-bg: #ffffff;
                --modal-border: #e4e4e7;
                --modal-shadow: 0 20px 40px rgba(0, 0, 0, 0.18);
                --modal-divider: rgba(0, 0, 0, 0.08);
                --modal-desc-color: #3f3f46;
                --modal-meta-bg: #f8fafc;
                --modal-meta-border: #e4e4e7;
                --modal-link-color: #2563eb;
                --modal-link-hover-bg: rgba(37, 99, 235, 0.08);
                --modal-link-hover-color: #1d4ed8;
                --modal-notices-bg: #f4f4f5;
            }
        }

        * {
            box-sizing: border-box;
            margin: 0;
            padding: 0;
        }

        ::selection {
            background: var(--selection-bg);
            color: var(--selection-color);
        }

        html, body {
            width: 100%;
            height: 100%;
            background-color: var(--bg-color);
            color: var(--text-color);
            font-family: var(--font-family);
            font-size: var(--font-size);
            line-height: 1.65;
            -webkit-font-smoothing: antialiased;
            -moz-osx-font-smoothing: grayscale;
            user-select: text;
            cursor: default;
            caret-color: transparent;
        }

        body {
            overflow-y: scroll;
        }

        /* Tab Bar Styles */
        #tab-bar {
            position: fixed;
            top: 0;
            left: 0;
            right: 0;
            height: 38px;
            background: var(--tab-bar-bg);
            border-bottom: 1px solid var(--border-color);
            display: flex;
            align-items: center;
            z-index: 9000;
            user-select: none;
            padding: 0 4px;
        }

        #tab-list {
            display: flex;
            align-items: center;
            height: 100%;
            overflow-x: auto;
            scrollbar-width: none;
            gap: 2px;
            flex: 1;
        }

        #tab-list::-webkit-scrollbar {
            display: none;
        }

        .tab-item {
            display: flex;
            align-items: center;
            height: 32px;
            padding: 0 10px;
            gap: 8px;
            border-radius: 6px 6px 0 0;
            cursor: grab;
            color: var(--muted-color);
            font-size: 13px;
            max-width: 200px;
            min-width: 80px;
            background: transparent;
            border: 1px solid transparent;
            border-bottom: none;
            position: relative;
            transition: background 0.15s ease, color 0.15s ease, opacity 0.15s ease;
        }

        .tab-item:active {
            cursor: grabbing;
        }

        .tab-item.dragging {
            opacity: 0.45;
            border: 1px dashed var(--tab-active-accent);
        }

        .tab-item:hover {
            background: var(--tab-hover-bg);
            color: var(--text-color);
        }

        .tab-item.active {
            background: var(--bg-color);
            color: var(--heading-color);
            border-color: var(--border-color);
            border-top: 2px solid var(--tab-active-accent);
            font-weight: 500;
        }

        .tab-title {
            overflow: hidden;
            text-overflow: ellipsis;
            white-space: nowrap;
            flex: 1;
            pointer-events: none;
        }

        .tab-close {
            display: flex;
            align-items: center;
            justify-content: center;
            width: 18px;
            height: 18px;
            border-radius: 4px;
            font-size: 14px;
            opacity: 0.5;
            cursor: pointer;
            transition: opacity 0.15s ease, background 0.15s ease;
        }

        .tab-close:hover {
            background: var(--tab-close-hover-bg);
            opacity: 1;
            color: var(--tab-close-hover-color);
        }

        #btn-new-tab {
            width: 30px;
            height: 30px;
            display: flex;
            align-items: center;
            justify-content: center;
            cursor: pointer;
            color: var(--muted-color);
            font-size: 18px;
            border-radius: 6px;
            margin-left: 4px;
            margin-right: 8px;
            transition: background 0.15s ease, color 0.15s ease;
        }

        #btn-new-tab:hover {
            background: var(--tab-hover-bg);
            color: var(--heading-color);
        }

        #btn-about {
            width: 28px;
            height: 28px;
            display: flex;
            align-items: center;
            justify-content: center;
            cursor: pointer;
            color: var(--muted-color);
            font-size: 15px;
            border-radius: 6px;
            margin-right: 6px;
            margin-left: auto;
            transition: background 0.15s ease, color 0.15s ease;
            user-select: none;
        }

        #btn-about:hover {
            background: var(--tab-hover-bg);
            color: var(--heading-color);
        }

        /* Content Panes */
        #tab-panes {
            margin-top: 38px;
            min-height: calc(100% - 38px);
        }

        .tab-pane {
            display: none;
        }

        .tab-pane.active {
            display: block;
        }

        .reader-container {
            max-width: var(--content-width);
            margin: 0 auto;
            padding: 40px 32px 120px 32px;
        }

        h1, h2, h3, h4, h5, h6 {
            color: var(--heading-color);
            font-weight: 550;
            line-height: 1.3;
            margin-top: 1.5em;
            margin-bottom: 0.6em;
            scroll-margin-top: 50px;
        }

        h1 {
            font-size: 2.05em;
            font-weight: 580;
            margin-top: 0.5em;
            margin-bottom: 0.8em;
            padding-bottom: 0.3em;
            border-bottom: 1px solid var(--border-color);
        }

        h2 {
            font-size: 1.5em;
            font-weight: 550;
            padding-bottom: 0.25em;
            border-bottom: 1px solid var(--h2-border-color);
        }

        h3 { font-size: 1.25em; font-weight: 550; }
        h4 { font-size: 1.1em; font-weight: 500; }
        h5 { font-size: 0.95em; font-weight: 500; text-transform: uppercase; letter-spacing: 0.05em; color: var(--muted-color); }
        h6 { font-size: 0.9em; font-weight: 500; color: var(--muted-color); }

        p {
            margin-top: 0;
            margin-bottom: 1.1em;
        }

        strong, b {
            font-weight: 600;
            color: var(--heading-color);
        }

        em, i {
            font-style: italic;
        }

        a {
            color: var(--link-color);
            text-decoration: none;
            cursor: pointer;
        }

        a:hover {
            text-decoration: underline;
        }

        hr {
            border: none;
            border-top: 1px solid var(--border-color);
            margin: 2.2em 0;
        }

        blockquote {
            margin: 1.4em 0;
            padding: 12px 18px;
            background: var(--blockquote-bg);
            border-left: 4px solid var(--blockquote-border);
            border-radius: 0 6px 6px 0;
            color: var(--blockquote-color);
        }

        blockquote p {
            color: var(--blockquote-color);
            margin-bottom: 0.6em;
            line-height: 1.6;
        }

        blockquote > :last-child {
            margin-bottom: 0;
        }

        /* GitHub-style Markdown Alerts / Callouts */
        .markdown-alert {
            margin: 1.4em 0;
            padding: 12px 18px;
            border-left: 4px solid;
            border-radius: 0 6px 6px 0;
            background: rgba(255, 255, 255, 0.02);
        }

        .markdown-alert-header {
            display: flex;
            align-items: center;
            gap: 8px;
            font-size: 0.9em;
            font-weight: 600;
            margin-bottom: 6px;
        }

        .markdown-alert-header svg {
            flex-shrink: 0;
        }

        .markdown-alert p {
            margin-bottom: 0.5em;
            line-height: 1.6;
            color: var(--blockquote-color);
        }

        .markdown-alert > :last-child {
            margin-bottom: 0;
        }

        .markdown-alert-note {
            border-left-color: #3b82f6;
            background: rgba(59, 130, 246, 0.08);
        }
        .markdown-alert-note .markdown-alert-header {
            color: var(--alert-note-color);
        }

        .markdown-alert-tip {
            border-left-color: #10b981;
            background: rgba(16, 185, 129, 0.08);
        }
        .markdown-alert-tip .markdown-alert-header {
            color: var(--alert-tip-color);
        }

        .markdown-alert-important {
            border-left-color: #a855f7;
            background: rgba(168, 85, 247, 0.08);
        }
        .markdown-alert-important .markdown-alert-header {
            color: var(--alert-important-color);
        }

        .markdown-alert-warning {
            border-left-color: #f59e0b;
            background: rgba(245, 158, 11, 0.08);
        }
        .markdown-alert-warning .markdown-alert-header {
            color: var(--alert-warning-color);
        }

        .markdown-alert-caution {
            border-left-color: #ef4444;
            background: rgba(239, 68, 68, 0.08);
        }
        .markdown-alert-caution .markdown-alert-header {
            color: var(--alert-caution-color);
        }

        code {
            font-family: var(--code-font-family);
            font-size: 0.88em;
            background: var(--inline-code-bg);
            color: var(--inline-code-color);
            padding: 0.2em 0.45em;
            border-radius: 4px;
        }

        /* Fenced Code Block Wrapper, Header & Copy Button */
        .code-block-wrapper {
            position: relative;
            background: var(--code-bg);
            border: 1px solid var(--border-color);
            border-radius: 8px;
            margin: 1.4em 0;
            overflow: hidden;
        }

        .code-block-header {
            display: flex;
            align-items: center;
            justify-content: space-between;
            padding: 6px 12px;
            background: var(--code-header-bg);
            border-bottom: 1px solid var(--code-header-border);
            font-size: 12px;
            font-family: var(--font-family);
            user-select: none;
            min-height: 28px;
        }

        .code-lang-label {
            color: var(--code-lang-color);
            font-weight: 600;
            font-size: 11px;
            letter-spacing: 0.04em;
            font-family: var(--code-font-family);
        }

        .code-copy-btn {
            background: transparent;
            border: 1px solid transparent;
            color: var(--muted-color);
            cursor: pointer;
            padding: 2px 8px;
            border-radius: 4px;
            font-size: 11.5px;
            font-family: var(--font-family);
            transition: all 0.15s ease;
            margin-left: auto;
        }

        .code-copy-btn:hover {
            background: var(--copy-hover-bg);
            color: var(--heading-color);
            border-color: var(--border-color);
        }

        .code-copy-btn.copied {
            color: var(--copy-copied-color);
            border-color: var(--copy-copied-border);
        }

        .code-block-wrapper pre {
            margin: 0;
            border: none;
            border-radius: 0;
            padding: 14px 18px;
            background: transparent;
        }

        pre {
            background: var(--code-bg);
            border: 1px solid var(--border-color);
            border-radius: 8px;
            padding: 14px 18px;
            margin: 1.4em 0;
            overflow-x: auto;
            line-height: 1.5;
            white-space: pre;
            word-wrap: normal;
        }

        pre code {
            background: transparent;
            color: var(--code-text);
            padding: 0;
            border-radius: 0;
            font-size: 0.90em;
            font-family: var(--code-font-family);
            white-space: pre;
            word-spacing: normal;
            word-break: normal;
            tab-size: 4;
        }

        /* Prism Syntax Highlighting */
        .token.comment, .token.prolog, .token.doctype, .token.cdata {
            color: var(--prism-comment) !important;
            font-style: italic;
        }
        .token.punctuation {
            color: var(--prism-punctuation) !important;
        }
        .token.property, .token.tag, .token.boolean, .token.number, .token.constant, .token.symbol, .token.deleted {
            color: var(--prism-property) !important;
        }
        .token.selector, .token.attr-name, .token.string, .token.char, .token.builtin, .token.inserted {
            color: var(--prism-string) !important;
        }
        .token.operator, .token.entity, .token.url, .language-css .token.string, .style .token.string {
            color: var(--prism-operator) !important;
        }
        .token.atrule, .token.attr-value, .token.keyword {
            color: var(--prism-keyword) !important;
            font-weight: 500;
        }
        .token.function, .token.class-name {
            color: var(--prism-function) !important;
        }
        .token.regex, .token.important, .token.variable {
            color: var(--prism-regex) !important;
        }

        ul, ol {
            margin: 1em 0 1.2em 0;
            padding-left: 2em;
        }

        li {
            margin-bottom: 0.35em;
        }

        li > ul, li > ol {
            margin: 0.3em 0 0.5em 0;
        }

        li.task-list-item {
            list-style-type: none;
            margin-left: -1.4em;
        }

        input[type="checkbox"] {
            margin-right: 0.5em;
            pointer-events: none;
        }

        table {
            width: 100%;
            border-collapse: collapse;
            margin: 1.6em 0;
            display: table;
            overflow-x: auto;
        }

        th, td {
            border: 1px solid var(--table-border);
            padding: 10px 14px;
            text-align: left;
        }

        th {
            background: var(--table-header-bg);
            font-weight: 600;
            color: var(--heading-color);
        }

        tr:nth-child(even) {
            background: var(--table-even-bg);
        }

        img {
            max-width: 100%;
            height: auto;
            border-radius: 6px;
            margin: 1.2em 0;
            display: block;
        }

        /* Mermaid Diagram Styles */
        .mermaid-container {
            display: flex;
            justify-content: center;
            align-items: center;
            margin: 1.6em 0;
            padding: 24px 20px;
            background: var(--code-bg);
            border: 1px solid var(--border-color);
            border-radius: 8px;
            overflow-x: auto;
        }

        .mermaid-container svg {
            max-width: 100%;
            height: auto;
            display: block;
        }

        /* ER & Class diagram table boxes theme */
        .mermaid-container svg .entityBox,
        .mermaid-container svg .classBox {
            fill: var(--mermaid-box-fill) !important;
            stroke: var(--mermaid-box-stroke) !important;
        }

        .mermaid-container svg .attributeBoxOdd {
            fill: var(--mermaid-box-fill) !important;
            stroke: var(--mermaid-box-stroke) !important;
        }

        .mermaid-container svg .attributeBoxEven {
            fill: var(--mermaid-box-even-fill) !important;
            stroke: var(--mermaid-box-stroke) !important;
        }

        .mermaid-container svg text,
        .mermaid-container svg .entityLabel,
        .mermaid-container svg .entityTitleText,
        .mermaid-container svg .classTitleText,
        .mermaid-container svg .labelText,
        .mermaid-container svg .nodeLabel {
            fill: var(--mermaid-text-fill) !important;
            color: var(--mermaid-text-fill) !important;
        }

        .mermaid-container svg .relationshipLabelBox {
            fill: var(--mermaid-rel-bg) !important;
            stroke: var(--mermaid-box-stroke) !important;
        }

        .mermaid-error-container {
            margin: 1.6em 0;
            border: 1px solid rgba(239, 68, 68, 0.35);
            border-radius: 8px;
            background: rgba(239, 68, 68, 0.04);
            overflow: hidden;
        }

        .mermaid-error-header {
            display: flex;
            align-items: center;
            gap: 10px;
            padding: 8px 14px;
            background: rgba(239, 68, 68, 0.12);
            border-bottom: 1px solid rgba(239, 68, 68, 0.2);
            font-size: 12.5px;
        }

        .mermaid-error-badge {
            color: var(--mermaid-err-badge);
            font-weight: 600;
            white-space: nowrap;
        }

        .mermaid-error-text {
            color: var(--mermaid-err-text);
            font-family: var(--code-font-family);
            font-size: 11.5px;
            overflow: hidden;
            text-overflow: ellipsis;
            white-space: nowrap;
            flex: 1;
        }

        .mermaid-error-container .code-block-wrapper {
            margin: 0;
            border: none;
            border-radius: 0;
        }

        /* In-page Find UI */
        #find-box {
            display: none;
            position: fixed;
            top: 48px;
            right: 24px;
            background: var(--find-bg);
            border: 1px solid var(--find-border);
            border-radius: 8px;
            box-shadow: var(--find-shadow);
            padding: 8px 12px;
            z-index: 9999;
            align-items: center;
            gap: 8px;
        }

        #find-box input {
            background: var(--find-input-bg);
            border: 1px solid var(--find-border);
            color: var(--heading-color);
            border-radius: 4px;
            padding: 6px 10px;
            font-size: 14px;
            outline: none;
            width: 220px;
        }

        #find-box input:focus {
            border-color: var(--tab-active-accent);
        }

        #find-box button {
            background: var(--find-btn-bg);
            border: none;
            color: var(--heading-color);
            border-radius: 4px;
            padding: 6px 10px;
            font-size: 13px;
            cursor: pointer;
        }

        #find-box button:hover {
            background: var(--find-btn-hover-bg);
        }

        #find-box #find-close {
            background: transparent;
            color: var(--muted-color);
            font-weight: bold;
            padding: 4px 8px;
        }

        #find-box #find-close:hover {
            color: var(--heading-color);
        }

        /* Modal Dialog Styles */
        .modal-overlay {
            position: fixed;
            top: 0;
            left: 0;
            right: 0;
            bottom: 0;
            background: var(--modal-overlay-bg);
            backdrop-filter: blur(4px);
            z-index: 99999;
            display: flex;
            align-items: center;
            justify-content: center;
            padding: 20px;
        }

        .modal-card {
            background: var(--modal-bg);
            border: 1px solid var(--modal-border);
            border-radius: 12px;
            width: 460px;
            max-width: 95vw;
            box-shadow: var(--modal-shadow);
            overflow: hidden;
            animation: modalFadeIn 0.15s ease-out;
        }

        @keyframes modalFadeIn {
            from { opacity: 0; transform: scale(0.96); }
            to { opacity: 1; transform: scale(1); }
        }

        .modal-header {
            display: flex;
            align-items: center;
            gap: 14px;
            padding: 20px 24px 16px 24px;
            border-bottom: 1px solid var(--modal-divider);
            position: relative;
        }

        .modal-app-icon {
            flex-shrink: 0;
            width: 44px;
            height: 44px;
            border-radius: 8px;
            overflow: hidden;
            background: var(--bg-color);
            display: flex;
            align-items: center;
            justify-content: center;
        }

        .modal-app-title h2 {
            margin: 0;
            font-size: 1.15em;
            font-weight: 600;
            color: var(--heading-color);
            border: none;
            padding: 0;
        }

        .modal-version {
            font-size: 12px;
            color: var(--muted-color);
            font-family: var(--code-font-family);
            margin-top: 2px;
        }

        .modal-close-btn {
            position: absolute;
            top: 16px;
            right: 18px;
            background: transparent;
            border: none;
            color: var(--muted-color);
            font-size: 16px;
            cursor: pointer;
            width: 28px;
            height: 28px;
            border-radius: 6px;
            display: flex;
            align-items: center;
            justify-content: center;
            transition: all 0.15s ease;
        }

        .modal-close-btn:hover {
            background: var(--copy-hover-bg);
            color: var(--heading-color);
        }

        .modal-body {
            padding: 18px 24px 22px 24px;
        }

        .modal-desc {
            font-size: 13.5px;
            color: var(--modal-desc-color);
            margin-bottom: 16px;
            line-height: 1.45;
        }

        .modal-meta-section {
            background: var(--modal-meta-bg);
            border: 1px solid var(--modal-meta-border);
            border-radius: 8px;
            padding: 10px 14px;
            margin-bottom: 16px;
        }

        .modal-meta-row {
            display: flex;
            justify-content: space-between;
            align-items: center;
            font-size: 12.5px;
            padding: 4px 0;
        }

        .modal-meta-row:not(:last-child) {
            border-bottom: 1px solid var(--modal-divider);
        }

        .modal-meta-label {
            color: var(--muted-color);
        }

        .modal-meta-value {
            color: var(--heading-color);
            font-weight: 500;
        }

        .modal-footer-links {
            display: flex;
            justify-content: flex-end;
        }

        .modal-link-btn {
            background: transparent;
            border: 1px solid var(--table-border);
            color: var(--modal-link-color);
            font-size: 12px;
            padding: 5px 12px;
            border-radius: 6px;
            cursor: pointer;
            transition: all 0.15s ease;
            font-family: var(--font-family);
        }

        .modal-link-btn:hover {
            background: var(--modal-link-hover-bg);
            border-color: var(--tab-active-accent);
            color: var(--modal-link-hover-color);
        }

        .modal-notices-header {
            display: flex;
            align-items: center;
            justify-content: space-between;
            margin-bottom: 12px;
        }

        .modal-back-btn {
            background: transparent;
            border: none;
            color: var(--link-color);
            font-size: 12.5px;
            cursor: pointer;
            padding: 4px 6px;
            border-radius: 4px;
            font-family: var(--font-family);
        }

        .modal-back-btn:hover {
            text-decoration: underline;
        }

        .modal-notices-title {
            font-size: 12px;
            color: var(--muted-color);
            font-weight: 500;
        }

        .modal-notices-scroll {
            max-height: 280px;
            overflow-y: auto;
            background: var(--modal-notices-bg);
            border: 1px solid var(--border-color);
            border-radius: 6px;
            padding: 10px 12px;
        }

        .modal-notices-text {
            font-family: var(--code-font-family);
            font-size: 11px;
            color: var(--muted-color);
            white-space: pre-wrap;
            word-break: break-word;
            margin: 0;
            padding: 0;
            background: transparent;
            border: none;
            line-height: 1.45;
        }
    </style>
</head>
<body>
    <div id="tab-bar">
        <div id="tab-list"></div>
        <div id="btn-new-tab" title="Abrir Arquivo (Ctrl+O)"><svg xmlns="http://www.w3.org/2000/svg" width="17" height="17" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="m6 14 1.5-2.9A2 2 0 0 1 9.24 10H20a2 2 0 0 1 1.94 2.5l-1.54 6a2 2 0 0 1-1.95 1.5H4a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h3.9a2 2 0 0 1 1.69.9l.81 1.2a2 2 0 0 0 1.67.9H18a2 2 0 0 1 2 2v2" /></svg></div>
        <div id="btn-about" title="About MarkdownReader">&#x24D8;</div>
    </div>

    <div id="find-box">
        <input type="text" id="find-input" placeholder="Buscar no documento..." autocomplete="off">
        <button id="find-prev" title="Anterior (Shift+Enter)">&#x25B2;</button>
        <button id="find-next" title="Próximo (Enter)">&#x25BC;</button>
        <button id="find-close" title="Fechar (Esc)">&#x2715;</button>
    </div>

    <div id="about-overlay" class="modal-overlay" style="display: none;">
        <div class="modal-card" id="about-modal-card">
            <div class="modal-header">
                <div class="modal-app-icon">
                    <img src="http://mdasset.localhost/__app_icon.png" width="44" height="44" alt="MarkdownReader" style="margin: 0; border-radius: 8px;" />
                </div>
                <div class="modal-app-title">
                    <h2>MarkdownReader</h2>
                    <div class="modal-version">Version __APP_VERSION__</div>
                </div>
                <button class="modal-close-btn" id="about-close-btn" title="Close (Esc)">&#x2715;</button>
            </div>
            
            <div class="modal-body" id="about-main-view">
                <p class="modal-desc">Lightweight Markdown Reader for Windows</p>
                
                <div class="modal-meta-section">
                    <div class="modal-meta-row">
                        <span class="modal-meta-label">Author</span>
                        <span class="modal-meta-value">Sergio Righi</span>
                    </div>
                    <div class="modal-meta-row">
                        <span class="modal-meta-label">Copyright</span>
                        <span class="modal-meta-value">&copy; 2026 Sergio Righi</span>
                    </div>
                    <div class="modal-meta-row">
                        <span class="modal-meta-label">License</span>
                        <span class="modal-meta-value">MIT License</span>
                    </div>
                </div>

                <div class="modal-footer-links">
                    <button class="modal-link-btn" id="btn-show-notices">Third-Party Notices</button>
                </div>
            </div>

            <div class="modal-body" id="about-notices-view" style="display: none;">
                <div class="modal-notices-header">
                    <button class="modal-back-btn" id="btn-notices-back">&larr; Back to About</button>
                    <span class="modal-notices-title">Third-Party Notices</span>
                </div>
                <div class="modal-notices-scroll">
                    <pre class="modal-notices-text">__THIRD_PARTY_NOTICES__</pre>
                </div>
            </div>
        </div>
    </div>

    <div id="tab-panes"></div>

    <script>
        __PRISM_BUNDLE__
    </script>

    <script>
        (function() {
            const tabs = [];
            let activeTabId = null;
            let draggedTabEl = null;

            const tabList = document.getElementById('tab-list');
            const tabPanes = document.getElementById('tab-panes');
            const btnNewTab = document.getElementById('btn-new-tab');

            const langDisplayMap = {
                'rs': 'rust', 'rust': 'rust',
                'py': 'python', 'python': 'python',
                'js': 'javascript', 'javascript': 'javascript',
                'ts': 'typescript', 'typescript': 'typescript',
                'sh': 'bash', 'bash': 'bash', 'shell': 'bash', 'zsh': 'bash',
                'ps1': 'powershell', 'powershell': 'powershell', 'pwsh': 'powershell',
                'json': 'json',
                'yml': 'yaml', 'yaml': 'yaml',
                'html': 'html', 'xml': 'xml', 'svg': 'svg', 'markup': 'markup',
                'css': 'css', 'scss': 'scss', 'less': 'less',
                'sql': 'sql',
                'cs': 'csharp', 'csharp': 'csharp',
                'java': 'java',
                'c': 'c',
                'cpp': 'cpp', 'c++': 'cpp',
                'md': 'markdown', 'markdown': 'markdown',
                'txt': 'text', 'text': 'text', 'plain': 'text'
            };

            function copyText(textToCopy, copyBtn) {
                function showCopied() {
                    copyBtn.textContent = 'Copied';
                    copyBtn.classList.add('copied');
                    setTimeout(() => {
                        copyBtn.textContent = 'Copy';
                        copyBtn.classList.remove('copied');
                    }, 1500);
                }

                if (navigator.clipboard && navigator.clipboard.writeText) {
                    navigator.clipboard.writeText(textToCopy).then(showCopied).catch(() => {
                        fallbackCopy(textToCopy, showCopied);
                    });
                } else {
                    fallbackCopy(textToCopy, showCopied);
                }
            }

            function enhanceCodeBlocks(container) {
                container.querySelectorAll('pre > code').forEach(codeEl => {
                    // Skip mermaid blocks as they will be handled by renderMermaidBlocks
                    if (codeEl.classList.contains('language-mermaid')) return;

                    const preEl = codeEl.parentElement;
                    if (!preEl || preEl.parentElement.classList.contains('code-block-wrapper')) return;

                    let rawLang = '';
                    for (const cls of Array.from(codeEl.classList)) {
                        if (cls.startsWith('language-')) {
                            rawLang = cls.replace('language-', '').trim().toLowerCase();
                            break;
                        }
                    }

                    const displayLang = langDisplayMap[rawLang] || rawLang;

                    // Wrapper
                    const wrapper = document.createElement('div');
                    wrapper.className = 'code-block-wrapper';

                    // Header bar
                    const header = document.createElement('div');
                    header.className = 'code-block-header';

                    if (displayLang) {
                        const label = document.createElement('span');
                        label.className = 'code-lang-label';
                        label.textContent = displayLang;
                        header.appendChild(label);
                    } else {
                        // Empty spacer when no language
                        const spacer = document.createElement('span');
                        header.appendChild(spacer);
                    }

                    const copyBtn = document.createElement('button');
                    copyBtn.className = 'code-copy-btn';
                    copyBtn.textContent = 'Copy';
                    copyBtn.title = 'Copy code';

                    copyBtn.addEventListener('click', () => {
                        copyText(codeEl.textContent, copyBtn);
                    });

                    header.appendChild(copyBtn);

                    preEl.parentNode.insertBefore(wrapper, preEl);
                    wrapper.appendChild(header);
                    wrapper.appendChild(preEl);

                    // Syntax highlight via Prism
                    if (typeof Prism !== 'undefined') {
                        Prism.highlightElement(codeEl);
                    }
                });
            }

            let mermaidLoadingPromise = null;
            let mermaidCounter = 0;

            function isLightTheme() {
                return window.matchMedia && window.matchMedia('(prefers-color-scheme: light)').matches;
            }

            function getMermaidConfig() {
                const light = isLightTheme();
                const themeVariables = light ? {
                    darkMode: false,
                    background: '#f8fafc',
                    mainBkg: '#f4f4f5',
                    nodeBorder: '#d4d4d8',
                    nodeTextColor: '#18181b',
                    primaryColor: '#f4f4f5',
                    primaryTextColor: '#18181b',
                    primaryBorderColor: '#d4d4d8',
                    secondaryColor: '#ffffff',
                    secondaryTextColor: '#3f3f46',
                    secondaryBorderColor: '#d4d4d8',
                    tertiaryColor: '#f8fafc',
                    tertiaryTextColor: '#52525b',
                    tertiaryBorderColor: '#e4e4e7',
                    textColor: '#18181b',
                    lineColor: '#71717a',
                    clusterBkg: '#f4f4f5',
                    clusterBorder: '#d4d4d8',
                    edgeLabelBackground: '#ffffff',
                    defaultLinkColor: '#71717a',
                    titleColor: '#09090b',
                    actorBkg: '#f4f4f5',
                    actorBorder: '#d4d4d8',
                    actorTextColor: '#18181b',
                    actorLineColor: '#a1a1aa',
                    signalColor: '#52525b',
                    signalTextColor: '#18181b',
                    labelBoxBkgColor: '#f4f4f5',
                    labelBoxBorderColor: '#d4d4d8',
                    labelTextColor: '#18181b',
                    loopTextColor: '#3f3f46',
                    noteBorderColor: '#d4d4d8',
                    noteBkgColor: '#fef9c3',
                    noteTextColor: '#18181b',
                    activationBorderColor: '#2563eb',
                    activationBkgColor: '#dbeafe',
                    sequenceNumberColor: '#ffffff',
                    labelColor: '#18181b',
                    altBackground: '#f4f4f5',
                    classText: '#18181b',
                    relationColor: '#71717a',
                    relationLabelBackground: '#ffffff',
                    relationLabelColor: '#3f3f46',
                    attributeBackgroundColorOdd: '#f4f4f5',
                    attributeBackgroundColorEven: '#ffffff',
                    entityBorder: '#d4d4d8',
                    entityBkg: '#f4f4f5',
                    git0: '#2563eb',
                    git1: '#0284c7',
                    git2: '#4f46e5',
                    git3: '#7c3aed',
                    git4: '#0d9488',
                    git5: '#64748b',
                    git6: '#475569',
                    git7: '#334155',
                    gitBranchLabel0: '#ffffff',
                    gitBranchLabel1: '#ffffff',
                    gitBranchLabel2: '#ffffff',
                    gitBranchLabel3: '#ffffff',
                    gitBranchLabel4: '#ffffff',
                    gitBranchLabel5: '#ffffff',
                    gitBranchLabel6: '#ffffff',
                    gitBranchLabel7: '#ffffff',
                    gitInv0: '#ffffff',
                    sectionBkgColor: '#f4f4f5',
                    altSectionBkgColor: '#ffffff',
                    sectionBkgColor2: '#f8fafc',
                    taskBorderColor: '#2563eb',
                    taskBkgColor: '#3b82f6',
                    taskTextColor: '#ffffff',
                    taskTextLightColor: '#18181b',
                    taskTextOutsideColor: '#3f3f46',
                    activeTaskBorderColor: '#1d4ed8',
                    activeTaskBkgColor: '#2563eb',
                    gridColor: '#e4e4e7',
                    doneTaskBkgColor: '#cbd5e1',
                    doneTaskBorderColor: '#94a3b8',
                    critBorderColor: '#dc2626',
                    critBkgColor: '#ef4444',
                    todayLineColor: '#2563eb'
                } : {
                    darkMode: true,
                    background: '#18181b',
                    mainBkg: '#222226',
                    nodeBorder: '#3f3f46',
                    nodeTextColor: '#e4e4e7',
                    primaryColor: '#222226',
                    primaryTextColor: '#e4e4e7',
                    primaryBorderColor: '#3f3f46',
                    secondaryColor: '#1c1c20',
                    secondaryTextColor: '#d4d4d8',
                    secondaryBorderColor: '#3f3f46',
                    tertiaryColor: '#18181b',
                    tertiaryTextColor: '#a1a1aa',
                    tertiaryBorderColor: '#27272a',
                    textColor: '#e4e4e7',
                    lineColor: '#71717a',
                    clusterBkg: '#1c1c20',
                    clusterBorder: '#2e2e33',
                    edgeLabelBackground: '#18181b',
                    defaultLinkColor: '#71717a',
                    titleColor: '#fafafa',
                    actorBkg: '#222226',
                    actorBorder: '#3f3f46',
                    actorTextColor: '#e4e4e7',
                    actorLineColor: '#52525b',
                    signalColor: '#a1a1aa',
                    signalTextColor: '#e4e4e7',
                    labelBoxBkgColor: '#222226',
                    labelBoxBorderColor: '#3f3f46',
                    labelTextColor: '#e4e4e7',
                    loopTextColor: '#d4d4d8',
                    noteBorderColor: '#3f3f46',
                    noteBkgColor: '#27272a',
                    noteTextColor: '#e4e4e7',
                    activationBorderColor: '#3b82f6',
                    activationBkgColor: '#1e293b',
                    sequenceNumberColor: '#fafafa',
                    labelColor: '#e4e4e7',
                    altBackground: '#222226',
                    classText: '#e4e4e7',
                    relationColor: '#71717a',
                    relationLabelBackground: '#18181b',
                    relationLabelColor: '#d4d4d8',
                    attributeBackgroundColorOdd: '#222226',
                    attributeBackgroundColorEven: '#1c1c20',
                    entityBorder: '#3f3f46',
                    entityBkg: '#222226',
                    git0: '#3b82f6',
                    git1: '#60a5fa',
                    git2: '#818cf8',
                    git3: '#a78bfa',
                    git4: '#38bdf8',
                    git5: '#94a3b8',
                    git6: '#64748b',
                    git7: '#475569',
                    gitBranchLabel0: '#fafafa',
                    gitBranchLabel1: '#fafafa',
                    gitBranchLabel2: '#fafafa',
                    gitBranchLabel3: '#fafafa',
                    gitBranchLabel4: '#fafafa',
                    gitBranchLabel5: '#fafafa',
                    gitBranchLabel6: '#fafafa',
                    gitBranchLabel7: '#fafafa',
                    gitInv0: '#18181b',
                    sectionBkgColor: '#1c1c20',
                    altSectionBkgColor: '#222226',
                    sectionBkgColor2: '#18181b',
                    taskBorderColor: '#3f3f46',
                    taskBkgColor: '#2563eb',
                    taskTextColor: '#fafafa',
                    taskTextLightColor: '#e4e4e7',
                    taskTextOutsideColor: '#d4d4d8',
                    activeTaskBorderColor: '#60a5fa',
                    activeTaskBkgColor: '#1d4ed8',
                    gridColor: '#27272a',
                    doneTaskBkgColor: '#334155',
                    doneTaskBorderColor: '#475569',
                    critBorderColor: '#ef4444',
                    critBkgColor: '#991b1b',
                    todayLineColor: '#3b82f6'
                };

                return {
                    startOnLoad: false,
                    theme: 'base',
                    securityLevel: 'strict',
                    suppressErrorRendering: true,
                    fontFamily: 'Inter, system-ui, sans-serif',
                    themeVariables
                };
            }

            async function rerenderMermaidDiagrams() {
                if (typeof mermaid === 'undefined') return;
                mermaid.initialize(getMermaidConfig());
                const containers = Array.from(document.querySelectorAll('.mermaid-container[data-mermaid-src]'));
                for (const containerDiv of containers) {
                    const rawCode = containerDiv.getAttribute('data-mermaid-src');
                    if (!rawCode) continue;
                    mermaidCounter++;
                    const uniqueId = 'mermaid-retheme-' + mermaidCounter;
                    try {
                        const result = await mermaid.render(uniqueId, rawCode);
                        const svg = typeof result === 'string' ? result : (result && result.svg ? result.svg : '');
                        if (svg && svg.includes('<svg')) {
                            containerDiv.innerHTML = svg;
                            if (result && typeof result.bindFunctions === 'function') {
                                result.bindFunctions(containerDiv);
                            }
                        }
                    } catch (_) {
                        const tempEl = document.getElementById(uniqueId) || document.getElementById('d' + uniqueId);
                        if (tempEl) tempEl.remove();
                    }
                }
            }

            if (window.matchMedia) {
                const colorSchemeQuery = window.matchMedia('(prefers-color-scheme: light)');
                if (colorSchemeQuery.addEventListener) {
                    colorSchemeQuery.addEventListener('change', () => {
                        rerenderMermaidDiagrams();
                    });
                }
            }

            function loadMermaidScript() {
                if (mermaidLoadingPromise) return mermaidLoadingPromise;
                mermaidLoadingPromise = new Promise((resolve, reject) => {
                    if (typeof mermaid !== 'undefined') {
                        resolve();
                        return;
                    }
                    const script = document.createElement('script');
                    script.src = 'http://mdasset.localhost/__mermaid.min.js';
                    script.onload = () => {
                        try {
                            mermaid.initialize(getMermaidConfig());
                            resolve();
                        } catch (err) {
                            reject(err);
                        }
                    };
                    script.onerror = () => reject(new Error('Failed to load local mermaid bundle'));
                    document.head.appendChild(script);
                });
                return mermaidLoadingPromise;
            }

            function escapeHtml(str) {
                return str
                    .replace(/&/g, '&amp;')
                    .replace(/</g, '&lt;')
                    .replace(/>/g, '&gt;')
                    .replace(/"/g, '&quot;')
                    .replace(/'/g, '&#039;');
            }

            async function renderMermaidBlocks(container, tabId) {
                const mermaidCodes = Array.from(container.querySelectorAll('pre > code.language-mermaid'));
                if (mermaidCodes.length === 0) return;

                try {
                    await loadMermaidScript();
                } catch (err) {
                    console.error('Failed to load Mermaid:', err);
                    return;
                }

                for (const codeEl of mermaidCodes) {
                    const preEl = codeEl.parentElement;
                    if (!preEl || preEl.getAttribute('data-mermaid-done')) continue;
                    preEl.setAttribute('data-mermaid-done', 'true');

                    const rawCode = codeEl.textContent.trim();
                    mermaidCounter++;
                    const uniqueId = 'mermaid-diag-' + tabId + '-' + mermaidCounter;

                    try {
                        const result = await mermaid.render(uniqueId, rawCode);
                        let svg = '';
                        let bindFunctions = null;
                        if (typeof result === 'string') {
                            svg = result;
                        } else if (result && typeof result.svg === 'string') {
                            svg = result.svg;
                            bindFunctions = result.bindFunctions;
                        }

                        if (!svg || typeof svg !== 'string' || !svg.includes('<svg')) {
                            throw new Error('Mermaid returned no SVG content');
                        }

                        const containerDiv = document.createElement('div');
                        containerDiv.className = 'mermaid-container';
                        containerDiv.setAttribute('data-mermaid-src', rawCode);
                        containerDiv.innerHTML = svg;
                        if (typeof bindFunctions === 'function') {
                            bindFunctions(containerDiv);
                        }
                        preEl.parentNode.replaceChild(containerDiv, preEl);
                    } catch (diagErr) {
                        const tempEl = document.getElementById(uniqueId) || document.getElementById('d' + uniqueId);
                        if (tempEl) tempEl.remove();

                        let errMsg = 'Error rendering Mermaid diagram';
                        if (diagErr) {
                            if (typeof diagErr.str === 'string' && diagErr.str) {
                                errMsg = diagErr.str;
                            } else if (typeof diagErr.message === 'string' && diagErr.message) {
                                errMsg = diagErr.message;
                            } else if (typeof diagErr === 'string') {
                                errMsg = diagErr;
                            }
                        }

                        const errContainer = document.createElement('div');
                        errContainer.className = 'mermaid-error-container';

                        const errHeader = document.createElement('div');
                        errHeader.className = 'mermaid-error-header';
                        errHeader.innerHTML = `
                            <span class="mermaid-error-badge">⚠️ Diagram Error</span>
                            <span class="mermaid-error-text">${escapeHtml(errMsg)}</span>
                        `;
                        errContainer.appendChild(errHeader);

                        const wrapper = document.createElement('div');
                        wrapper.className = 'code-block-wrapper';

                        const header = document.createElement('div');
                        header.className = 'code-block-header';

                        const label = document.createElement('span');
                        label.className = 'code-lang-label';
                        label.textContent = 'mermaid';
                        header.appendChild(label);

                        const copyBtn = document.createElement('button');
                        copyBtn.className = 'code-copy-btn';
                        copyBtn.textContent = 'Copy';
                        copyBtn.title = 'Copy Mermaid source';
                        copyBtn.addEventListener('click', () => copyText(rawCode, copyBtn));
                        header.appendChild(copyBtn);

                        const fallbackPre = document.createElement('pre');
                        const fallbackCode = document.createElement('code');
                        fallbackCode.className = 'language-mermaid';
                        fallbackCode.textContent = rawCode;
                        fallbackPre.appendChild(fallbackCode);

                        wrapper.appendChild(header);
                        wrapper.appendChild(fallbackPre);
                        errContainer.appendChild(wrapper);

                        preEl.parentNode.replaceChild(errContainer, preEl);
                    }
                }
            }

            function enhanceAlertsAndQuotes(container) {
                container.querySelectorAll('blockquote').forEach(bq => {
                    const firstP = bq.querySelector('p');
                    if (!firstP) return;

                    const text = firstP.innerHTML.trim();
                    const match = text.match(/^\[!(NOTE|TIP|IMPORTANT|WARNING|CAUTION|NOTA|DICA|AVISO|IMPORTANTE|CUIDADO|ATENCAO|COMENTARIO)\]/i);
                    if (match) {
                        const rawType = match[1].toUpperCase();
                        let alertType = 'note';
                        let alertLabel = 'Nota';
                        let iconSvg = '';

                        if (rawType === 'NOTE' || rawType === 'NOTA' || rawType === 'COMENTARIO') {
                            alertType = 'note';
                            alertLabel = (rawType === 'COMENTARIO') ? 'Comentário' : 'Nota';
                            iconSvg = '<svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="10"></circle><line x1="12" y1="16" x2="12" y2="12"></line><line x1="12" y1="8" x2="12.01" y2="8"></line></svg>';
                        } else if (rawType === 'TIP' || rawType === 'DICA') {
                            alertType = 'tip';
                            alertLabel = 'Dica';
                            iconSvg = '<svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M8.5 14.5A2.5 2.5 0 0 0 11 12c0-1.38-.5-2-1-3-1.072-2.143-.224-4.054 2-6 .5 2.5 2 4.9 4 6.5 2 1.6 3 3.5 3 5.5a7 7 0 1 1-14 0c0-1.153.433-2.294 1-3a2.5 2.5 0 0 0 2.5 2.5z"></path></svg>';
                        } else if (rawType === 'IMPORTANT' || rawType === 'IMPORTANTE') {
                            alertType = 'important';
                            alertLabel = 'Importante';
                            iconSvg = '<svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="10"></circle><line x1="12" y1="8" x2="12" y2="12"></line><line x1="12" y1="16" x2="12.01" y2="16"></line></svg>';
                        } else if (rawType === 'WARNING' || rawType === 'AVISO' || rawType === 'ALERTA') {
                            alertType = 'warning';
                            alertLabel = 'Aviso';
                            iconSvg = '<svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="m21.73 18-8-14a2 2 0 0 0-3.48 0l-8 14A2 2 0 0 0 4 21h16a2 2 0 0 0 1.73-3Z"></path><line x1="12" y1="9" x2="12" y2="13"></line><line x1="12" y1="17" x2="12.01" y2="17"></line></svg>';
                        } else if (rawType === 'CAUTION' || rawType === 'CUIDADO' || rawType === 'ATENCAO') {
                            alertType = 'caution';
                            alertLabel = 'Cuidado';
                            iconSvg = '<svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><polygon points="7.86 2 16.14 2 22 7.86 22 16.14 16.14 22 7.86 22 2 16.14 2 7.86 7.86 2"></polygon><line x1="12" y1="8" x2="12" y2="12"></line><line x1="12" y1="16" x2="12.01" y2="16"></line></svg>';
                        }

                        let remainingHtml = text.substring(match[0].length).replace(/^<br\s*\/?>/i, '').trim();
                        if (remainingHtml) {
                            firstP.innerHTML = remainingHtml;
                        } else {
                            firstP.remove();
                        }

                        bq.classList.add('markdown-alert', 'markdown-alert-' + alertType);
                        const headerEl = document.createElement('div');
                        headerEl.className = 'markdown-alert-header';
                        headerEl.innerHTML = `${iconSvg}<span>${alertLabel}</span>`;
                        bq.insertBefore(headerEl, bq.firstChild);
                    }
                });
            }

            function fallbackCopy(text, callback) {
                const ta = document.createElement('textarea');
                ta.value = text;
                ta.style.position = 'fixed';
                ta.style.opacity = '0';
                document.body.appendChild(ta);
                ta.select();
                try {
                    document.execCommand('copy');
                    callback();
                } catch (e) {}
                document.body.removeChild(ta);
            }

            function notifyRust(payload) {
                if (window.ipc) {
                    window.ipc.postMessage(JSON.stringify(payload));
                }
            }

            function syncTabsOrderFromDOM() {
                const chips = Array.from(tabList.querySelectorAll('.tab-item'));
                const newOrderIds = chips.map(el => parseInt(el.getAttribute('data-tab-id'), 10));
                tabs.sort((a, b) => newOrderIds.indexOf(a.id) - newOrderIds.indexOf(b.id));
            }

            function enableTabDrag(tabEl) {
                tabEl.setAttribute('draggable', 'true');

                tabEl.addEventListener('dragstart', (e) => {
                    draggedTabEl = tabEl;
                    tabEl.classList.add('dragging');
                    e.dataTransfer.effectAllowed = 'move';
                    e.dataTransfer.setData('text/plain', tabEl.getAttribute('data-tab-id'));
                });

                tabEl.addEventListener('dragend', () => {
                    tabEl.classList.remove('dragging');
                    draggedTabEl = null;
                    syncTabsOrderFromDOM();
                });

                tabEl.addEventListener('dragover', (e) => {
                    e.preventDefault();
                    e.dataTransfer.dropEffect = 'move';
                    if (!draggedTabEl || draggedTabEl === tabEl) return;

                    const rect = tabEl.getBoundingClientRect();
                    const midPoint = rect.left + rect.width / 2;
                    if (e.clientX < midPoint) {
                        tabList.insertBefore(draggedTabEl, tabEl);
                    } else {
                        tabList.insertBefore(draggedTabEl, tabEl.nextSibling);
                    }
                });
            }

            function normalizePathForMatch(filePath) {
                return filePath.replace(/\\/g, '/').replace(/^\/\/\?\//, '').toLowerCase();
            }

            window.addOrActivateTab = function(tabData, shouldActivate) {
                if (tabData.path) {
                    const normNew = normalizePathForMatch(tabData.path);
                    const existing = tabs.find(t => t.path && normalizePathForMatch(t.path) === normNew);
                    if (existing) {
                        activateTab(existing.id);
                        return;
                    }
                }

                tabs.push({
                    id: tabData.id,
                    path: tabData.path,
                    title: tabData.title,
                    scrollY: 0
                });

                // Create Tab Chip
                const tabEl = document.createElement('div');
                tabEl.className = 'tab-item';
                tabEl.setAttribute('data-tab-id', tabData.id);
                tabEl.title = tabData.path || tabData.title;

                const titleEl = document.createElement('span');
                titleEl.className = 'tab-title';
                titleEl.textContent = tabData.title;

                const closeEl = document.createElement('span');
                closeEl.className = 'tab-close';
                closeEl.textContent = '×';
                closeEl.title = 'Fechar Aba (Ctrl+W)';

                tabEl.appendChild(titleEl);
                tabEl.appendChild(closeEl);
                tabList.appendChild(tabEl);

                // Enable Drag and Drop Reordering
                enableTabDrag(tabEl);

                // Create Pane
                const paneEl = document.createElement('div');
                paneEl.className = 'tab-pane';
                paneEl.id = 'pane-' + tabData.id;

                const container = document.createElement('div');
                container.className = 'reader-container';
                container.innerHTML = tabData.html_body;
                paneEl.appendChild(container);
                tabPanes.appendChild(paneEl);

                // Enhance code blocks with language labels, copy buttons, and Prism highlighting
                enhanceCodeBlocks(container);

                // Render Mermaid diagrams lazily if any exist in the tab
                renderMermaidBlocks(container, tabData.id);

                // Enhance alert callouts and blockquote comments
                enhanceAlertsAndQuotes(container);

                // Tab Click
                tabEl.addEventListener('click', (e) => {
                    if (e.target === closeEl) return;
                    activateTab(tabData.id);
                });

                // Tab Middle Click
                tabEl.addEventListener('auxclick', (e) => {
                    if (e.button === 1) {
                        e.preventDefault();
                        window.closeTab(tabData.id);
                    }
                });

                // Close Button Click
                closeEl.addEventListener('click', (e) => {
                    e.stopPropagation();
                    window.closeTab(tabData.id);
                });

                if (shouldActivate || tabs.length === 1) {
                    activateTab(tabData.id);
                }
            };

            function activateTab(tabId) {
                if (activeTabId === tabId) return;

                if (activeTabId !== null) {
                    const currentTab = tabs.find(t => t.id === activeTabId);
                    if (currentTab) {
                        currentTab.scrollY = window.scrollY;
                    }
                    const oldPane = document.getElementById('pane-' + activeTabId);
                    if (oldPane) oldPane.classList.remove('active');
                    const oldTabEl = document.querySelector(`.tab-item[data-tab-id="${activeTabId}"]`);
                    if (oldTabEl) oldTabEl.classList.remove('active');
                }

                activeTabId = tabId;
                const newTab = tabs.find(t => t.id === tabId);
                if (newTab) {
                    const newPane = document.getElementById('pane-' + tabId);
                    if (newPane) newPane.classList.add('active');
                    const newTabEl = document.querySelector(`.tab-item[data-tab-id="${tabId}"]`);
                    if (newTabEl) {
                        newTabEl.classList.add('active');
                        newTabEl.scrollIntoView({ behavior: 'smooth', block: 'nearest', inline: 'nearest' });
                    }
                    window.scrollTo(0, newTab.scrollY || 0);
                    notifyRust({ action: 'tab_changed', id: tabId, title: newTab.title, path: newTab.path });
                }
            }

            window.closeTab = function(tabId) {
                const idx = tabs.findIndex(t => t.id === tabId);
                if (idx === -1) return;

                const tab = tabs[idx];
                const closedPath = tab ? tab.path : null;

                const wasActive = activeTabId === tabId;
                tabs.splice(idx, 1);

                const tabEl = document.querySelector(`.tab-item[data-tab-id="${tabId}"]`);
                if (tabEl) tabEl.remove();
                const paneEl = document.getElementById('pane-' + tabId);
                if (paneEl) paneEl.remove();

                if (closedPath) {
                    notifyRust({ action: 'tab_closed', path: closedPath });
                }

                if (tabs.length === 0) {
                    activeTabId = null;
                    notifyRust({ action: 'all_tabs_closed' });
                    return;
                }

                if (wasActive) {
                    const nextIdx = Math.min(idx, tabs.length - 1);
                    activateTab(tabs[nextIdx].id);
                }
            };

            window.updateTabContentByPath = function(filePath, newHtmlBody) {
                const normTarget = normalizePathForMatch(filePath);
                const tab = tabs.find(t => t.path && normalizePathForMatch(t.path) === normTarget);
                if (!tab) return;

                tab.html_body = newHtmlBody;

                const paneEl = document.getElementById('pane-' + tab.id);
                if (!paneEl) return;

                const container = paneEl.querySelector('.reader-container');
                if (!container) return;

                const isCurrent = (activeTabId === tab.id);
                const prevScrollY = isCurrent ? window.scrollY : (tab.scrollY || 0);

                container.innerHTML = newHtmlBody;

                enhanceCodeBlocks(container);
                renderMermaidBlocks(container, tab.id);
                enhanceAlertsAndQuotes(container);

                if (isCurrent) {
                    window.scrollTo(0, prevScrollY);
                } else {
                    tab.scrollY = prevScrollY;
                }
            };

            window.nextTab = function() {
                if (tabs.length <= 1) return;
                const idx = tabs.findIndex(t => t.id === activeTabId);
                const nextIdx = (idx + 1) % tabs.length;
                activateTab(tabs[nextIdx].id);
            };

            window.prevTab = function() {
                if (tabs.length <= 1) return;
                const idx = tabs.findIndex(t => t.id === activeTabId);
                const prevIdx = (idx - 1 + tabs.length) % tabs.length;
                activateTab(tabs[prevIdx].id);
            };

            window.closeActiveTab = function() {
                if (activeTabId !== null) {
                    window.closeTab(activeTabId);
                }
            };

            btnNewTab.addEventListener('click', () => {
                notifyRust({ action: 'open_file' });
            });

            // About modal implementation
            const btnAbout = document.getElementById('btn-about');
            const aboutOverlay = document.getElementById('about-overlay');
            const aboutCloseBtn = document.getElementById('about-close-btn');
            const aboutMainView = document.getElementById('about-main-view');
            const aboutNoticesView = document.getElementById('about-notices-view');
            const btnShowNotices = document.getElementById('btn-show-notices');
            const btnNoticesBack = document.getElementById('btn-notices-back');

            function openAbout() {
                if (aboutMainView && aboutNoticesView) {
                    aboutMainView.style.display = 'block';
                    aboutNoticesView.style.display = 'none';
                }
                if (aboutOverlay) {
                    aboutOverlay.style.display = 'flex';
                }
            }

            function closeAbout() {
                if (aboutOverlay) {
                    aboutOverlay.style.display = 'none';
                }
            }

            if (btnAbout) btnAbout.addEventListener('click', openAbout);
            if (aboutCloseBtn) aboutCloseBtn.addEventListener('click', closeAbout);
            if (aboutOverlay) {
                aboutOverlay.addEventListener('click', (e) => {
                    if (e.target === aboutOverlay) {
                        closeAbout();
                    }
                });
            }
            if (btnShowNotices && aboutMainView && aboutNoticesView) {
                btnShowNotices.addEventListener('click', () => {
                    aboutMainView.style.display = 'none';
                    aboutNoticesView.style.display = 'block';
                });
            }
            if (btnNoticesBack && aboutMainView && aboutNoticesView) {
                btnNoticesBack.addEventListener('click', () => {
                    aboutNoticesView.style.display = 'none';
                    aboutMainView.style.display = 'block';
                });
            }

            // In-page search implementation
            const findBox = document.getElementById('find-box');
            const findInput = document.getElementById('find-input');
            const findPrev = document.getElementById('find-prev');
            const findNext = document.getElementById('find-next');
            const findClose = document.getElementById('find-close');

            function openFind() {
                findBox.style.display = 'flex';
                findInput.focus();
                findInput.select();
            }

            function closeFind() {
                findBox.style.display = 'none';
            }

            function doFind(backwards) {
                const query = findInput.value;
                if (!query) return;
                window.find(query, false, backwards, true, false, false, false);
            }

            window.addEventListener('keydown', (e) => {
                if ((e.ctrlKey || e.metaKey) && (e.key === 'f' || e.key === 'F')) {
                    e.preventDefault();
                    openFind();
                } else if ((e.ctrlKey || e.metaKey) && (e.key === 'w' || e.key === 'W')) {
                    e.preventDefault();
                    window.closeActiveTab();
                } else if ((e.ctrlKey || e.metaKey) && (e.key === 'o' || e.key === 'O')) {
                    e.preventDefault();
                    notifyRust({ action: 'open_file' });
                } else if (e.ctrlKey && e.key === 'Tab') {
                    e.preventDefault();
                    if (e.shiftKey) {
                        window.prevTab();
                    } else {
                        window.nextTab();
                    }
                } else if (e.key === 'Escape') {
                    if (aboutOverlay && aboutOverlay.style.display !== 'none') {
                        closeAbout();
                    } else {
                        closeFind();
                    }
                } else if (e.key === 'F3') {
                    e.preventDefault();
                    doFind(e.shiftKey);
                }
            });

            findInput.addEventListener('keydown', (e) => {
                if (e.key === 'Enter') {
                    e.preventDefault();
                    doFind(e.shiftKey);
                } else if (e.key === 'Escape') {
                    e.preventDefault();
                    closeFind();
                }
            });

            findNext.addEventListener('click', () => doFind(false));
            findPrev.addEventListener('click', () => doFind(true));
            findClose.addEventListener('click', closeFind);
        })();
    </script>
</body>
</html>"#;

    raw_template
        .replace("__FONT_FAMILY__", &config.font_family)
        .replace("__CODE_FONT_FAMILY__", &config.code_font_family)
        .replace("__FONT_SIZE__", &config.font_size.to_string())
        .replace("__CONTENT_WIDTH__", &config.content_width.to_string())
        .replace("__PRISM_BUNDLE__", PRISM_JS)
        .replace("__APP_VERSION__", APP_VERSION)
        .replace("__THIRD_PARTY_NOTICES__", &escape_html_text(THIRD_PARTY_NOTICES))
}

fn escape_html_text(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_render_basic_markdown_body() {
        let md = "# Title\n\nThis is a **bold** paragraph with `inline code`.\n\n| H1 | H2 |\n|---|---|\n| C1 | C2 |";
        let html = render_markdown_body(md, None);
        
        assert!(html.contains("<h1>Title</h1>"));
        assert!(html.contains("<strong>bold</strong>"));
        assert!(html.contains("<code>inline code</code>"));
        assert!(html.contains("<table>"));
        assert!(html.contains("<th>H1</th>"));
        assert!(html.contains("<td>C1</td>"));
    }

    #[test]
    fn test_rewrite_relative_images() {
        let base = Path::new("E:/Docs");
        let md = "![Image](images/photo.png)\n![With Space](images/photo%20with%20space.png)\n![Acentuada](fotos/imagem%20com%20espa%C3%A7o%20e%20a%C3%A7%C3%A3o.png)\n![External](https://example.com/img.png)";
        let html = render_markdown_body(md, Some(base));

        assert!(html.contains("http://mdasset.localhost/asset-"));
        assert!(!html.contains("E:/Docs"));
        assert!(!html.contains("images/photo.png"));
        assert!(html.contains("https://example.com/img.png"));
    }

    #[test]
    fn raw_html_is_rendered_as_inert_text() {
        let html = render_markdown_body(
            "<script>alert('x')</script>\n\n<img src=x onerror=alert('x')>",
            None,
        );

        assert!(!html.contains("<script>"));
        assert!(!html.contains("<img"));
        assert!(html.contains("&lt;script&gt;"));
        assert!(html.contains("&lt;img"));
    }

    #[test]
    fn unsafe_link_and_image_schemes_are_neutralized() {
        let html = render_markdown_body(
            "[link](javascript:alert(1))\n\n[obfuscated](java\\\nscript:alert(1))\n\n![image](file:///C:/secret.png)\n\n![forged](http://mdasset.localhost/asset-1)",
            Some(Path::new("C:/Docs")),
        );

        assert!(html.contains("href=\"#\""));
        assert!(!html.contains("javascript:"));
        assert!(!html.contains("file:///C:/secret.png"));
        assert!(!html.contains("http://mdasset.localhost/asset-1"));
    }

    #[test]
    fn absolute_local_image_paths_are_neutralized() {
        let html = render_markdown_body(
            "![secret](C:/Windows/Web/Wallpaper/image.png)",
            Some(Path::new("C:/Docs")),
        );

        assert!(!html.contains("mdasset.localhost"));
        assert!(!html.contains("C:/Windows"));
    }

    #[test]
    fn shell_csp_blocks_network_fetches_and_frames() {
        let shell = build_shell_html(&Config::default());

        assert!(shell.contains("connect-src 'none'"));
        assert!(shell.contains("object-src 'none'"));
        assert!(shell.contains("frame-src 'none'"));
    }

    #[test]
    fn test_build_shell_html() {
        let config = Config::default();
        let shell = build_shell_html(&config);

        assert!(shell.contains("id=\"tab-bar\""));
        assert!(shell.contains("id=\"tab-list\""));
        assert!(shell.contains("id=\"btn-new-tab\""));
        assert!(shell.contains("m6 14 1.5-2.9A2 2 0 0 1 9.24 10H20"));
        assert!(shell.contains("id=\"btn-about\""));
        assert!(shell.contains("id=\"find-box\""));
        assert!(shell.contains("id=\"tab-panes\""));
        assert!(shell.contains("window.addOrActivateTab"));
        assert!(shell.contains("enableTabDrag"));
        assert!(shell.contains("enhanceCodeBlocks"));
        assert!(shell.contains("code-copy-btn"));
        assert!(shell.contains("Prism"));
    }

    #[test]
    fn test_fenced_code_blocks_render() {
        let md = "```rust\nfn hello() -> &'static str {\n    \"world\"\n}\n```\n\n```\nplain text code block\n```";
        let html = render_markdown_body(md, None);
        assert!(html.contains("<pre><code class=\"language-rust\">"));
        assert!(html.contains("fn hello() -&gt; &amp;&#39;static str {") || html.contains("fn hello() -&gt; &amp;'static str {"));
        assert!(html.contains("plain text code block"));
    }

    #[test]
    fn test_prism_bundle_in_shell() {
        let config = Config::default();
        let shell = build_shell_html(&config);
        assert!(shell.contains(".token.keyword"));
        assert!(shell.contains(".token.string"));
        assert!(shell.contains(".token.function"));
        assert!(shell.contains(".token.comment"));
        assert!(shell.contains("Prism.languages.rust"));
        assert!(shell.contains("Prism.languages.python"));
    }

    #[test]
    fn test_mermaid_markdown_fenced_block() {
        let md = "```mermaid\ngraph TD\n    A[Start] --> B[End]\n```";
        let html = render_markdown_body(md, None);
        assert!(html.contains("<pre><code class=\"language-mermaid\">"));
        assert!(html.contains("graph TD"));
        assert!(html.contains("A[Start] --&gt; B[End]"));
    }

    #[test]
    fn test_mermaid_shell_integration() {
        let config = Config::default();
        let shell = build_shell_html(&config);
        assert!(shell.contains(".mermaid-container"));
        assert!(shell.contains(".mermaid-error-container"));
        assert!(shell.contains("renderMermaidBlocks"));
        assert!(shell.contains("__mermaid.min.js"));
        assert!(shell.contains("http://mdasset.localhost"));
    }

    #[test]
    fn test_about_modal_shell_integration() {
        let config = Config::default();
        let shell = build_shell_html(&config);

        assert!(shell.contains("id=\"btn-about\""));
        assert!(shell.contains("id=\"about-overlay\""));
        assert!(shell.contains("id=\"about-modal-card\""));
        assert!(shell.contains("id=\"about-close-btn\""));
        assert!(shell.contains("id=\"btn-show-notices\""));
        assert!(shell.contains("id=\"btn-notices-back\""));
        assert!(shell.contains("Version 1.2.0"));
        assert!(shell.contains("Sergio Righi"));
        assert!(shell.contains("© 2026 Sergio Righi") || shell.contains("&copy; 2026 Sergio Righi"));
        assert!(shell.contains("MIT License"));
        assert!(shell.contains("__app_icon.png"));
        assert!(shell.contains("Third-Party Software Notices"));
    }

    #[test]
    fn test_alerts_and_quotes_shell_integration() {
        let config = Config::default();
        let shell = build_shell_html(&config);

        assert!(shell.contains(".markdown-alert"));
        assert!(shell.contains(".markdown-alert-note"));
        assert!(shell.contains(".markdown-alert-tip"));
        assert!(shell.contains(".markdown-alert-warning"));
        assert!(shell.contains("enhanceAlertsAndQuotes"));
        assert!(shell.contains("updateTabContentByPath"));
        assert!(shell.contains("@media (prefers-color-scheme: light)"));
        assert!(shell.contains("color-scheme: dark light"));
    }

    #[test]
    fn test_blockquote_and_comments_render() {
        let md = "> Este é um comentário em citação\n\n> [!NOTE]\n> Nota formatada";
        let html = render_markdown_body(md, None);
        assert!(html.contains("<blockquote>"));
        assert!(html.contains("Este é um comentário em citação"));
        assert!(html.contains("[!NOTE]"));
    }
}
