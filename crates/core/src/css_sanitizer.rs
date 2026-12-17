use crate::traits::CoreError;
use cssparser::{Parser, ParserInput, Token};
use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;

const MAX_AT_RULE_DEPTH: usize = 4;

fn allowed_properties() -> &'static HashSet<&'static str> {
    static SET: OnceLock<HashSet<&'static str>> = OnceLock::new();
    SET.get_or_init(|| {
        [
            "color",
            "background",
            "background-color",
            "background-image",
            "background-size",
            "background-position",
            "background-repeat",
            "border",
            "border-top",
            "border-right",
            "border-bottom",
            "border-left",
            "border-color",
            "border-width",
            "border-style",
            "border-radius",
            "box-shadow",
            "text-shadow",
            "opacity",
            "font-family",
            "font-size",
            "font-weight",
            "letter-spacing",
            "line-height",
            "text-transform",
            "padding",
            "padding-top",
            "padding-right",
            "padding-bottom",
            "padding-left",
            "gap",
            "filter",
            "backdrop-filter",
            "outline",
            "outline-color",
            "outline-offset",
            "z-index",
            "position",
        ]
        .into_iter()
        .collect()
    })
}

/// Generates `@font-face` rules exclusively from loader-validated `.woff2` assets.
pub fn generate_font_face_css(font_assets: &[(String, String)]) -> String {
    let mut out = String::new();
    for (family, url) in font_assets {
        let safe_family: String = family
            .chars()
            .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_' || *c == ' ')
            .collect();
        if safe_family.trim().is_empty() {
            continue;
        }
        out.push_str(&format!(
            "@font-face {{ font-family: \"{}\"; src: url(\"{}\") format(\"woff2\"); font-display: swap; }}\n",
            safe_family.trim(),
            url
        ));
    }
    out
}

/// Parses and sanitizes skin CSS using `cssparser`.
/// - Rejects `@import`, `@font-face`, `@charset`, `@namespace`, and unknown at-rules.
/// - Recursively sanitizes `@media` and `@supports` blocks (up to depth 4).
/// - Requires every comma-separated selector to be scoped to `[data-slot=` or `[data-skin=`.
/// - Enforces property allowlist, rejects `position: fixed`, clamps `z-index` to `[-10, 20]`,
///   and allows `url(...)` only for relative paths present in `allowed_assets`.
pub fn sanitize_skin_css(
    raw: &str,
    allowed_assets: &HashMap<String, String>,
) -> Result<String, CoreError> {
    if raw.len() > 256 * 1024 {
        return Err(CoreError::Storage("skin CSS exceeds 256 KiB limit".into()));
    }
    let mut input = ParserInput::new(raw);
    let mut parser = Parser::new(&mut input);
    let mut out = String::new();
    sanitize_stylesheet_level(&mut parser, allowed_assets, 0, &mut out)?;
    Ok(out)
}

fn sanitize_stylesheet_level(
    parser: &mut Parser<'_, '_>,
    allowed_assets: &HashMap<String, String>,
    depth: usize,
    out: &mut String,
) -> Result<(), CoreError> {
    if depth > MAX_AT_RULE_DEPTH {
        return Err(CoreError::Storage("CSS nesting exceeds maximum depth".into()));
    }

    loop {
        while parser.try_parse(|p| p.expect_whitespace()).is_ok() {}
        if parser.is_exhausted() {
            break;
        }

        let start = parser.position();
        let first = match parser.next() {
            Ok(t) => t.clone(),
            Err(_) => break,
        };

        match first {
            Token::AtKeyword(ref kw) => {
                let kw_lower = kw.as_ref().to_ascii_lowercase();
                if kw_lower != "media" && kw_lower != "supports" {
                    return Err(CoreError::Storage(format!(
                        "disallowed CSS at-rule '@{kw_lower}'"
                    )));
                }
                let mut prelude_tokens = Vec::new();
                let mut found_block = false;
                loop {
                    let pos = parser.position();
                    match parser.next_including_whitespace() {
                        Ok(Token::CurlyBracketBlock) => {
                            found_block = true;
                            let prelude = parser.slice_from(start);
                            // strip trailing '{'
                            let prelude_clean = prelude.trim_end_matches('{').trim();
                            if prelude_clean.to_ascii_lowercase().contains("url(")
                                || prelude_clean.to_ascii_lowercase().contains("expression(")
                            {
                                return Err(CoreError::Storage(
                                    "disallowed function in at-rule prelude".into(),
                                ));
                            }
                            let _ = prelude_tokens;
                            let mut inner_out = String::new();
                            parser
                                .parse_nested_block(|nested| {
                                    sanitize_stylesheet_level(
                                        nested,
                                        allowed_assets,
                                        depth + 1,
                                        &mut inner_out,
                                    )
                                    .map_err(|e| nested.new_custom_error(e))
                                })
                                .map_err(|e: cssparser::ParseError<'_, CoreError>| match e.kind {
                                    cssparser::ParseErrorKind::Custom(ce) => ce,
                                    _ => CoreError::Storage(format!(
                                        "invalid CSS inside @{kw_lower} block"
                                    )),
                                })?;
                            if !inner_out.trim().is_empty() {
                                out.push_str(prelude_clean);
                                out.push_str(" {\n");
                                out.push_str(&inner_out);
                                out.push_str("}\n");
                            }
                            break;
                        }
                        Ok(Token::Semicolon) => {
                            return Err(CoreError::Storage(format!(
                                "unexpected semicolon in '@{kw_lower}'"
                            )));
                        }
                        Ok(t) => prelude_tokens.push((pos, t.clone())),
                        Err(_) => break,
                    }
                }
                if !found_block {
                    return Err(CoreError::Storage(format!(
                        "unclosed '@{kw_lower}' rule"
                    )));
                }
            }
            Token::Semicolon => continue,
            _ => {
                // Qualified style rule: read selector until '{'
                let mut selector_raw = String::new();
                let mut found_brace = false;
                // Re-read from start so we get exact selector text
                loop {
                    match parser.next_including_whitespace() {
                        Ok(Token::CurlyBracketBlock) => {
                            found_brace = true;
                            let full_slice = parser.slice_from(start);
                            let sel = full_slice.trim_end_matches('{').trim();
                            selector_raw.push_str(sel);
                            break;
                        }
                        Ok(Token::Semicolon) => {
                            return Err(CoreError::Storage("unexpected ';' in CSS selector".into()));
                        }
                        Ok(_) => {}
                        Err(_) => break,
                    }
                }
                if !found_brace {
                    return Err(CoreError::Storage("unclosed CSS rule".into()));
                }

                validate_selector_list(&selector_raw)?;

                let mut decls_out = String::new();
                parser
                    .parse_nested_block(|nested| {
                        sanitize_declaration_block(nested, allowed_assets, &mut decls_out)
                            .map_err(|e| nested.new_custom_error(e))
                    })
                    .map_err(|e: cssparser::ParseError<'_, CoreError>| match e.kind {
                        cssparser::ParseErrorKind::Custom(ce) => ce,
                        _ => CoreError::Storage("invalid CSS declaration block".into()),
                    })?;

                if !decls_out.is_empty() {
                    out.push_str(&selector_raw);
                    out.push_str(" {\n");
                    out.push_str(&decls_out);
                    out.push_str("}\n");
                }
            }
        }
    }

    Ok(())
}

fn validate_selector_list(raw: &str) -> Result<(), CoreError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(CoreError::Storage("empty CSS selector".into()));
    }

    // Split top-level comma-separated selectors respecting () and []
    let mut branches = Vec::new();
    let mut start = 0usize;
    let mut paren = 0i32;
    let mut bracket = 0i32;
    let mut in_quote: Option<char> = None;
    let mut prev_escape = false;

    for (idx, ch) in trimmed.char_indices() {
        if prev_escape {
            prev_escape = false;
            continue;
        }
        if ch == '\\' {
            prev_escape = true;
            continue;
        }
        if let Some(q) = in_quote {
            if ch == q {
                in_quote = None;
            }
            continue;
        }
        match ch {
            '"' | '\'' => in_quote = Some(ch),
            '(' => paren += 1,
            ')' => paren = (paren - 1).max(0),
            '[' => bracket += 1,
            ']' => bracket = (bracket - 1).max(0),
            ',' if paren == 0 && bracket == 0 => {
                branches.push(trimmed[start..idx].trim());
                start = idx + 1;
            }
            _ => {}
        }
    }
    branches.push(trimmed[start..].trim());

    for branch in branches {
        if branch.is_empty() {
            return Err(CoreError::Storage("empty selector in selector list".into()));
        }
        let lower = branch.to_ascii_lowercase();
        let has_slot = lower.contains("[data-slot=") || lower.contains("[data-skin=");
        if !has_slot {
            return Err(CoreError::Storage(format!(
                "selector '{branch}' must be scoped to [data-slot=...] or [data-skin=...]"
            )));
        }
        if lower.contains("[role=\"dialog\"]")
            || lower.contains("[role='dialog']")
            || lower.starts_with("html")
            || lower.starts_with("body")
            || lower.starts_with(":root")
            || lower.starts_with("*")
        {
            return Err(CoreError::Storage(format!(
                "selector '{branch}' targets disallowed root or modal element"
            )));
        }
        // Reject :not([data-slot=...]) bypass attempts
        if lower.contains(":not(") {
            let without_not = strip_not_clauses(&lower);
            if !without_not.contains("[data-slot=") && !without_not.contains("[data-skin=") {
                return Err(CoreError::Storage(format!(
                    "selector '{branch}' cannot rely on :not() for scoping"
                )));
            }
        }
    }

    Ok(())
}

fn strip_not_clauses(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let bytes = s.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if s[i..].starts_with(":not(") {
            i += 5;
            let mut depth = 1i32;
            while i < bytes.len() && depth > 0 {
                if bytes[i] == b'(' {
                    depth += 1;
                } else if bytes[i] == b')' {
                    depth -= 1;
                }
                i += 1;
            }
        } else {
            let ch = s[i..].chars().next().unwrap();
            out.push(ch);
            i += ch.len_utf8();
        }
    }
    out
}

fn sanitize_declaration_block(
    parser: &mut Parser<'_, '_>,
    allowed_assets: &HashMap<String, String>,
    out: &mut String,
) -> Result<(), CoreError> {
    loop {
        while parser.try_parse(|p| p.expect_whitespace()).is_ok() {}
        if parser.is_exhausted() {
            break;
        }
        if parser.try_parse(|p| p.expect_semicolon()).is_ok() {
            continue;
        }

        let prop = match parser.next() {
            Ok(Token::Ident(name)) => name.as_ref().to_string(),
            Ok(other) => {
                return Err(CoreError::Storage(format!(
                    "unexpected token in declaration block: {other:?}"
                )));
            }
            Err(_) => break,
        };

        parser
            .expect_colon()
            .map_err(|_| CoreError::Storage(format!("expected ':' after property '{prop}'")))?;

        let prop_lower = prop.to_ascii_lowercase();
        let is_custom_prop = prop.starts_with("--")
            && prop[2..]
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
        if !is_custom_prop && !allowed_properties().contains(prop_lower.as_str()) {
            return Err(CoreError::Storage(format!(
                "disallowed CSS property '{prop}'"
            )));
        }

        let val_out = sanitize_value_tokens(parser, &prop_lower, allowed_assets)?;
        if !val_out.is_empty() {
            out.push_str("  ");
            out.push_str(if is_custom_prop { &prop } else { &prop_lower });
            out.push_str(": ");
            out.push_str(&val_out);
            out.push_str(";\n");
        }
    }

    Ok(())
}

fn sanitize_value_tokens(
    parser: &mut Parser<'_, '_>,
    prop_lower: &str,
    allowed_assets: &HashMap<String, String>,
) -> Result<String, CoreError> {
    let mut parts = Vec::new();

    loop {
        let pos = parser.position();
        let next = parser.next_including_whitespace();
        let tok = match next {
            Ok(Token::Semicolon) => break,
            Ok(t) => t.clone(),
            Err(_) => break,
        };

        match tok {
            Token::WhiteSpace(_) => {
                if parts.last().map(|s: &String| s != " ").unwrap_or(false) {
                    parts.push(" ".to_string());
                }
            }
            Token::BadUrl(ref u) => {
                return Err(CoreError::Storage(format!("invalid CSS url({u})")));
            }
            Token::BadString(ref s) => {
                return Err(CoreError::Storage(format!("invalid CSS string '{s}'")));
            }
            Token::UnquotedUrl(ref u) => {
                let resolved = resolve_allowed_asset(u.as_ref(), allowed_assets)?;
                parts.push(format!("url(\"{resolved}\")"));
            }
            Token::Function(ref fname) => {
                let fl = fname.as_ref().to_ascii_lowercase();
                if fl == "expression" || fl == "eval" || fl == "-moz-binding" {
                    return Err(CoreError::Storage(format!(
                        "disallowed CSS function '{fl}()'"
                    )));
                }
                if fl == "url" {
                    let arg = parser
                        .parse_nested_block(|nested| {
                            while nested.try_parse(|p| p.expect_whitespace()).is_ok() {}
                            let s = match nested.next() {
                                Ok(Token::QuotedString(q)) => q.as_ref().to_string(),
                                Ok(Token::Ident(i)) => i.as_ref().to_string(),
                                _ => {
                                    return Err(nested.new_custom_error(CoreError::Storage(
                                        "invalid url() argument".into(),
                                    )));
                                }
                            };
                            Ok(s)
                        })
                        .map_err(|e: cssparser::ParseError<'_, CoreError>| match e.kind {
                            cssparser::ParseErrorKind::Custom(ce) => ce,
                            _ => CoreError::Storage("invalid url() function".into()),
                        })?;
                    let resolved = resolve_allowed_asset(&arg, allowed_assets)?;
                    parts.push(format!("url(\"{resolved}\")"));
                } else {
                    let inner = parser
                        .parse_nested_block(|nested| {
                            sanitize_value_tokens(nested, prop_lower, allowed_assets)
                                .map_err(|e| nested.new_custom_error(e))
                        })
                        .map_err(|e: cssparser::ParseError<'_, CoreError>| match e.kind {
                            cssparser::ParseErrorKind::Custom(ce) => ce,
                            _ => CoreError::Storage(format!("invalid arguments in '{fl}()'")),
                        })?;
                    parts.push(format!("{fl}({inner})"));
                }
            }
            Token::ParenthesisBlock => {
                let inner = parser
                    .parse_nested_block(|nested| {
                        sanitize_value_tokens(nested, prop_lower, allowed_assets)
                            .map_err(|e| nested.new_custom_error(e))
                    })
                    .map_err(|e: cssparser::ParseError<'_, CoreError>| match e.kind {
                        cssparser::ParseErrorKind::Custom(ce) => ce,
                        _ => CoreError::Storage("invalid CSS parenthesized expression".into()),
                    })?;
                parts.push(format!("({inner})"));
            }
            Token::CurlyBracketBlock | Token::SquareBracketBlock => {
                return Err(CoreError::Storage(
                    "unexpected block token inside CSS property value".into(),
                ));
            }
            Token::Ident(ref id) => {
                let id_l = id.as_ref().to_ascii_lowercase();
                if id_l.contains("javascript:")
                    || id_l.contains("vbscript:")
                    || id_l.contains("expression")
                    || id_l == "-moz-binding"
                    || id_l == "behavior"
                {
                    return Err(CoreError::Storage(format!(
                        "disallowed CSS identifier '{id_l}'"
                    )));
                }
                if prop_lower == "position" && id_l == "fixed" {
                    return Err(CoreError::Storage("position: fixed is not allowed in skins".into()));
                }
                parts.push(parser.slice_from(pos).trim_end_matches(';').trim().to_string());
            }
            Token::QuotedString(ref s) => {
                let s_l = s.as_ref().to_ascii_lowercase();
                if s_l.contains("javascript:") || s_l.contains("expression(") {
                    return Err(CoreError::Storage("disallowed string in CSS value".into()));
                }
                parts.push(parser.slice_from(pos).trim_end_matches(';').trim().to_string());
            }
            _ => {
                let slice = parser.slice_from(pos).trim_end_matches(';').trim().to_string();
                if !slice.is_empty() {
                    parts.push(slice);
                }
            }
        }
    }

    let joined = parts.concat().trim().to_string();

    if prop_lower == "z-index" {
        if let Ok(z) = joined.parse::<i32>() {
            return Ok(z.clamp(-10, 20).to_string());
        }
        if joined.eq_ignore_ascii_case("auto") {
            return Ok("auto".to_string());
        }
        return Err(CoreError::Storage(format!(
            "invalid z-index value '{joined}'"
        )));
    }

    Ok(joined)
}

fn resolve_allowed_asset(
    raw_url: &str,
    allowed_assets: &HashMap<String, String>,
) -> Result<String, CoreError> {
    let trimmed = raw_url.trim();
    let lower = trimmed.to_ascii_lowercase();
    if lower.starts_with("http://")
        || lower.starts_with("https://")
        || lower.starts_with("//")
        || lower.starts_with("data:")
        || lower.starts_with("javascript:")
        || lower.starts_with("file:")
        || lower.starts_with("asset:")
    {
        return Err(CoreError::Storage(format!(
            "remote or scheme CSS url '{trimmed}' is forbidden"
        )));
    }
    let normalized = trimmed.trim_start_matches("./").replace('\\', "/");
    if let Some(mapped) = allowed_assets.get(&normalized) {
        return Ok(mapped.clone());
    }
    Err(CoreError::Storage(format!(
        "CSS url('{trimmed}') does not reference a validated skin asset"
    )))
}
