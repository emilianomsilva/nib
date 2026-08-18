use toth_etl::metadata::CanonicalMetadata;

/// Formats a CanonicalMetadata record in APA 7th style.
pub fn cite_apa(meta: &CanonicalMetadata) -> String {
    let mut out = String::new();

    // Authors
    if !meta.authors.is_empty() {
        let count = meta.authors.len();
        if count > 7 {
            let mut formatted = Vec::new();
            for a in &meta.authors[..6] {
                let p = parse_name(a);
                let init = initial_given_names(&p.given);
                if init.is_empty() {
                    formatted.push(p.family);
                } else {
                    formatted.push(format!("{}, {}", p.family, init));
                }
            }
            out.push_str(&formatted.join(", "));
            out.push_str(", et al.");
        } else {
            let mut formatted = Vec::new();
            for a in &meta.authors {
                let p = parse_name(a);
                let init = initial_given_names(&p.given);
                if init.is_empty() {
                    formatted.push(p.family);
                } else {
                    formatted.push(format!("{}, {}", p.family, init));
                }
            }
            if formatted.len() == 1 {
                out.push_str(&formatted[0]);
            } else if formatted.len() == 2 {
                out.push_str(&format!("{}, & {}", formatted[0], formatted[1]));
            } else {
                let last = formatted.last().unwrap();
                let rest = &formatted[..formatted.len() - 1];
                out.push_str(&rest.join(", "));
                out.push_str(&format!(", & {}", last));
            }
        }
    }

    if !out.is_empty() && !out.ends_with('.') {
        out.push('.');
    }

    // Year
    if let Some(year) = meta.year {
        out.push_str(&format!(" ({}).", year));
    } else {
        out.push_str(" (n.d.).");
    }

    // Title
    let title_trimmed = meta.title.trim();
    if !title_trimmed.is_empty() {
        out.push(' ');
        out.push_str(title_trimmed);
        if !title_trimmed.ends_with('.')
            && !title_trimmed.ends_with('?')
            && !title_trimmed.ends_with('!')
        {
            out.push('.');
        }
    }

    // Container / Journal / Details
    let container = if let Some(ref j) = meta.journal {
        if !j.trim().is_empty() {
            Some(j.as_str())
        } else {
            None
        }
    } else if let Some(ref bt) = meta.book_title {
        if !bt.trim().is_empty() {
            Some(bt.as_str())
        } else {
            None
        }
    } else if let Some(ref cn) = meta.conference_name {
        if !cn.trim().is_empty() {
            Some(cn.as_str())
        } else {
            None
        }
    } else {
        None
    };

    if let Some(c) = container {
        out.push(' ');
        out.push_str(c.trim());

        if let Some(ref vol) = meta.volume {
            let v_trimmed = vol.trim();
            if !v_trimmed.is_empty() {
                out.push_str(&format!(", {}", v_trimmed));
                if let Some(ref iss) = meta.issue {
                    let i_trimmed = iss.trim();
                    if !i_trimmed.is_empty() {
                        out.push_str(&format!("({})", i_trimmed));
                    }
                }
            } else if let Some(ref iss) = meta.issue {
                let i_trimmed = iss.trim();
                if !i_trimmed.is_empty() {
                    out.push_str(&format!(", ({})", i_trimmed));
                }
            }
        } else if let Some(ref iss) = meta.issue {
            let i_trimmed = iss.trim();
            if !i_trimmed.is_empty() {
                out.push_str(&format!(", ({})", i_trimmed));
            }
        }

        if let Some(ref pages) = meta.pages {
            let p_trimmed = pages.trim();
            if !p_trimmed.is_empty() {
                out.push_str(&format!(", {}", p_trimmed));
            }
        }
        out.push('.');
    } else if let Some(ref publ) = meta.publisher {
        let pub_trimmed = publ.trim();
        if !pub_trimmed.is_empty() {
            out.push(' ');
            out.push_str(pub_trimmed);
            out.push('.');
        }
    }

    // DOI or URL
    if let Some(ref doi) = meta.doi {
        let d_trimmed = doi.trim();
        if !d_trimmed.is_empty() {
            out.push_str(&format!(" {}", normalize_doi_url(d_trimmed)));
        }
    } else if let Some(ref url) = meta.url {
        let u_trimmed = url.trim();
        if !u_trimmed.is_empty() {
            out.push_str(&format!(" {}", u_trimmed));
        }
    }

    clean_double_dots(out)
}

/// Formats a CanonicalMetadata record in MLA 9th style.
pub fn cite_mla(meta: &CanonicalMetadata) -> String {
    let mut out = String::new();

    if !meta.authors.is_empty() {
        let count = meta.authors.len();
        if count > 3 {
            let p = parse_name(&meta.authors[0]);
            let name_str = if p.given.is_empty() {
                p.family
            } else {
                format!("{}, {}", p.family, p.given)
            };
            out.push_str(&format!("{}, et al", name_str));
        } else if count == 1 {
            let p = parse_name(&meta.authors[0]);
            let name_str = if p.given.is_empty() {
                p.family
            } else {
                format!("{}, {}", p.family, p.given)
            };
            out.push_str(&name_str);
        } else if count == 2 {
            let p1 = parse_name(&meta.authors[0]);
            let p2 = parse_name(&meta.authors[1]);
            let n1 = if p1.given.is_empty() {
                p1.family
            } else {
                format!("{}, {}", p1.family, p1.given)
            };
            let n2 = if p2.given.is_empty() {
                p2.family
            } else {
                format!("{} {}", p2.given, p2.family)
            };
            out.push_str(&format!("{}, and {}", n1, n2));
        } else {
            let p1 = parse_name(&meta.authors[0]);
            let p2 = parse_name(&meta.authors[1]);
            let p3 = parse_name(&meta.authors[2]);
            let n1 = if p1.given.is_empty() {
                p1.family
            } else {
                format!("{}, {}", p1.family, p1.given)
            };
            let n2 = if p2.given.is_empty() {
                p2.family
            } else {
                format!("{} {}", p2.given, p2.family)
            };
            let n3 = if p3.given.is_empty() {
                p3.family
            } else {
                format!("{} {}", p3.given, p3.family)
            };
            out.push_str(&format!("{}, {}, and {}", n1, n2, n3));
        }
    }

    if !out.is_empty() && !out.ends_with('.') {
        out.push('.');
    }

    // Title in quotes
    let title_trimmed = meta.title.trim();
    if !title_trimmed.is_empty() {
        if !out.is_empty() {
            out.push(' ');
        }
        let end_punct = if title_trimmed.ends_with('.')
            || title_trimmed.ends_with('?')
            || title_trimmed.ends_with('!')
        {
            ""
        } else {
            "."
        };
        out.push_str(&format!("\"{}{}\"", title_trimmed, end_punct));
    }

    // Container / Journal / Book Title
    let container = if let Some(ref j) = meta.journal {
        if !j.trim().is_empty() {
            Some(j.as_str())
        } else {
            None
        }
    } else if let Some(ref bt) = meta.book_title {
        if !bt.trim().is_empty() {
            Some(bt.as_str())
        } else {
            None
        }
    } else if let Some(ref cn) = meta.conference_name {
        if !cn.trim().is_empty() {
            Some(cn.as_str())
        } else {
            None
        }
    } else {
        None
    };

    let mut details = Vec::new();
    if let Some(c) = container {
        details.push(c.trim().to_string());
    }

    if let Some(ref publ) = meta.publisher {
        let p_trimmed = publ.trim();
        if !p_trimmed.is_empty() {
            details.push(p_trimmed.to_string());
        }
    }

    if let Some(ref vol) = meta.volume {
        let v_trimmed = vol.trim();
        if !v_trimmed.is_empty() {
            details.push(format!("vol. {}", v_trimmed));
        }
    }

    if let Some(ref iss) = meta.issue {
        let i_trimmed = iss.trim();
        if !i_trimmed.is_empty() {
            details.push(format!("no. {}", i_trimmed));
        }
    }

    if let Some(year) = meta.year {
        details.push(year.to_string());
    }

    if let Some(ref pages) = meta.pages {
        let p_trimmed = pages.trim();
        if !p_trimmed.is_empty() {
            if p_trimmed.contains('-') {
                details.push(format!("pp. {}", p_trimmed));
            } else {
                details.push(format!("p. {}", p_trimmed));
            }
        }
    }

    if let Some(ref doi) = meta.doi {
        let d_trimmed = doi.trim();
        if !d_trimmed.is_empty() {
            details.push(normalize_doi_url(d_trimmed));
        }
    } else if let Some(ref url) = meta.url {
        let u_trimmed = url.trim();
        if !u_trimmed.is_empty() {
            details.push(u_trimmed.to_string());
        }
    }

    if !details.is_empty() {
        out.push(' ');
        let s = details.join(", ");
        out.push_str(&s);
        out.push('.');
    }

    clean_double_dots(out)
}

/// Formats a CanonicalMetadata record in Chicago 17th (Author-Date) style.
pub fn cite_chicago(meta: &CanonicalMetadata) -> String {
    let mut out = String::new();

    if !meta.authors.is_empty() {
        let count = meta.authors.len();
        if count > 3 {
            let p = parse_name(&meta.authors[0]);
            let name_str = if p.given.is_empty() {
                p.family
            } else {
                format!("{}, {}", p.family, p.given)
            };
            out.push_str(&format!("{}, et al.", name_str));
        } else if count == 1 {
            let p = parse_name(&meta.authors[0]);
            let name_str = if p.given.is_empty() {
                p.family
            } else {
                format!("{}, {}", p.family, p.given)
            };
            out.push_str(&name_str);
        } else if count == 2 {
            let p1 = parse_name(&meta.authors[0]);
            let p2 = parse_name(&meta.authors[1]);
            let n1 = if p1.given.is_empty() {
                p1.family
            } else {
                format!("{}, {}", p1.family, p1.given)
            };
            let n2 = if p2.given.is_empty() {
                p2.family
            } else {
                format!("{} {}", p2.given, p2.family)
            };
            out.push_str(&format!("{}, and {}", n1, n2));
        } else {
            let p1 = parse_name(&meta.authors[0]);
            let p2 = parse_name(&meta.authors[1]);
            let p3 = parse_name(&meta.authors[2]);
            let n1 = if p1.given.is_empty() {
                p1.family
            } else {
                format!("{}, {}", p1.family, p1.given)
            };
            let n2 = if p2.given.is_empty() {
                p2.family
            } else {
                format!("{} {}", p2.given, p2.family)
            };
            let n3 = if p3.given.is_empty() {
                p3.family
            } else {
                format!("{} {}", p3.given, p3.family)
            };
            out.push_str(&format!("{}, {}, and {}", n1, n2, n3));
        }
    }

    if !out.is_empty() && !out.ends_with('.') {
        out.push('.');
    }

    // Title in quotes
    let title_trimmed = meta.title.trim();
    if !title_trimmed.is_empty() {
        if !out.is_empty() {
            out.push(' ');
        }
        let end_punct = if title_trimmed.ends_with('.')
            || title_trimmed.ends_with('?')
            || title_trimmed.ends_with('!')
        {
            ""
        } else {
            "."
        };
        out.push_str(&format!("\"{}{}\"", title_trimmed, end_punct));
    }

    // Container / Journal / Book Title
    let container = if let Some(ref j) = meta.journal {
        if !j.trim().is_empty() {
            Some(j.as_str())
        } else {
            None
        }
    } else if let Some(ref bt) = meta.book_title {
        if !bt.trim().is_empty() {
            Some(bt.as_str())
        } else {
            None
        }
    } else if let Some(ref cn) = meta.conference_name {
        if !cn.trim().is_empty() {
            Some(cn.as_str())
        } else {
            None
        }
    } else {
        None
    };

    if let Some(c) = container {
        out.push(' ');
        out.push_str(c.trim());

        if let Some(ref vol) = meta.volume {
            let v_trimmed = vol.trim();
            if !v_trimmed.is_empty() {
                out.push_str(&format!(" {}", v_trimmed));
                if let Some(ref iss) = meta.issue {
                    let i_trimmed = iss.trim();
                    if !i_trimmed.is_empty() {
                        out.push_str(&format!(", no. {}", i_trimmed));
                    }
                }
            } else if let Some(ref iss) = meta.issue {
                let i_trimmed = iss.trim();
                if !i_trimmed.is_empty() {
                    out.push_str(&format!(", no. {}", i_trimmed));
                }
            }
        } else if let Some(ref iss) = meta.issue {
            let i_trimmed = iss.trim();
            if !i_trimmed.is_empty() {
                out.push_str(&format!(", no. {}", i_trimmed));
            }
        }

        if let Some(year) = meta.year {
            out.push_str(&format!(" ({})", year));
        }

        if let Some(ref pages) = meta.pages {
            let p_trimmed = pages.trim();
            if !p_trimmed.is_empty() {
                out.push_str(&format!(": {}", p_trimmed));
            }
        }
        out.push('.');
    } else {
        if let Some(ref publ) = meta.publisher {
            let p_trimmed = publ.trim();
            if !p_trimmed.is_empty() {
                out.push(' ');
                out.push_str(p_trimmed);
            }
        }
        if let Some(year) = meta.year {
            out.push_str(&format!(", {}", year));
        }
        out.push('.');
    }

    if let Some(ref doi) = meta.doi {
        let d_trimmed = doi.trim();
        if !d_trimmed.is_empty() {
            out.push_str(&format!(" {}", normalize_doi_url(d_trimmed)));
            if !out.ends_with('.') {
                out.push('.');
            }
        }
    } else if let Some(ref url) = meta.url {
        let u_trimmed = url.trim();
        if !u_trimmed.is_empty() {
            out.push_str(&format!(" {}", u_trimmed));
            if !out.ends_with('.') {
                out.push('.');
            }
        }
    }

    clean_double_dots(out)
}

/// Formats a CanonicalMetadata record in Brazilian ABNT (NBR 6023) style.
pub fn cite_abnt(meta: &CanonicalMetadata) -> String {
    let mut out = String::new();

    // 1. Authors (SOBRENOME, Nome; SOBRENOME, Nome.)
    if !meta.authors.is_empty() {
        let count = meta.authors.len();
        if count > 3 {
            let p = parse_name(&meta.authors[0]);
            let surname_upper = p.family.to_uppercase();
            if p.given.is_empty() {
                out.push_str(&format!("{} et al.", surname_upper));
            } else {
                out.push_str(&format!("{}, {} et al.", surname_upper, p.given));
            }
        } else {
            let mut formatted = Vec::new();
            for a in &meta.authors {
                let p = parse_name(a);
                let surname_upper = p.family.to_uppercase();
                if p.given.is_empty() {
                    formatted.push(surname_upper);
                } else {
                    formatted.push(format!("{}, {}", surname_upper, p.given));
                }
            }
            out.push_str(&formatted.join("; "));
            out.push('.');
        }
    }

    if !out.is_empty() && !out.ends_with('.') {
        out.push('.');
    }

    // 2. Title
    let title_trimmed = meta.title.trim();
    if !title_trimmed.is_empty() {
        if !out.is_empty() {
            out.push(' ');
        }
        out.push_str(title_trimmed);
        if !title_trimmed.ends_with('.')
            && !title_trimmed.ends_with('?')
            && !title_trimmed.ends_with('!')
        {
            out.push('.');
        }
    }

    // 3. Container & Publication details
    let mut details = Vec::new();

    if let Some(ref j) = meta.journal {
        let j_trimmed = j.trim();
        if !j_trimmed.is_empty() {
            details.push(j_trimmed.to_string());
        }
    } else if let Some(ref bt) = meta.book_title {
        let bt_trimmed = bt.trim();
        if !bt_trimmed.is_empty() {
            details.push(format!("In: {}", bt_trimmed));
        }
    } else if let Some(ref cn) = meta.conference_name {
        let cn_trimmed = cn.trim();
        if !cn_trimmed.is_empty() {
            details.push(format!("In: {}", cn_trimmed));
        }
    }

    if let Some(ref place) = meta.place {
        let p_trimmed = place.trim();
        if !p_trimmed.is_empty() {
            details.push(p_trimmed.to_string());
        }
    }

    if let Some(ref publ) = meta.publisher {
        let pub_trimmed = publ.trim();
        if !pub_trimmed.is_empty() {
            details.push(pub_trimmed.to_string());
        }
    }

    if let Some(ref vol) = meta.volume {
        let v_trimmed = vol.trim();
        if !v_trimmed.is_empty() {
            details.push(format!("v. {}", v_trimmed));
        }
    }

    if let Some(ref iss) = meta.issue {
        let i_trimmed = iss.trim();
        if !i_trimmed.is_empty() {
            details.push(format!("n. {}", i_trimmed));
        }
    }

    if let Some(ref pages) = meta.pages {
        let p_trimmed = pages.trim();
        if !p_trimmed.is_empty() {
            details.push(format!("p. {}", p_trimmed));
        }
    }

    if let Some(year) = meta.year {
        details.push(year.to_string());
    }

    if !details.is_empty() {
        out.push(' ');
        out.push_str(&details.join(", "));
        out.push('.');
    }

    // 4. Availability & Access
    if let Some(ref doi) = meta.doi {
        let d_trimmed = doi.trim();
        if !d_trimmed.is_empty() {
            out.push_str(&format!(
                " Disponível em: {}.",
                normalize_doi_url(d_trimmed)
            ));
        }
    } else if let Some(ref url) = meta.url {
        let u_trimmed = url.trim();
        if !u_trimmed.is_empty() {
            out.push_str(&format!(" Disponível em: {}.", u_trimmed));
        }
    }

    if let Some(ref access) = meta.access_date {
        let a_trimmed = access.trim();
        if !a_trimmed.is_empty() {
            out.push_str(&format!(" Acesso em: {}.", a_trimmed));
        }
    }

    clean_double_dots(out)
}

struct ParsedName {
    family: String,
    given: String,
}

fn parse_name(name: &str) -> ParsedName {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        return ParsedName {
            family: String::new(),
            given: String::new(),
        };
    }
    if let Some(idx) = trimmed.find(',') {
        return ParsedName {
            family: trimmed[..idx].trim().to_string(),
            given: trimmed[idx + 1..].trim().to_string(),
        };
    }
    let parts: Vec<&str> = trimmed.split_whitespace().collect();
    if parts.len() == 1 {
        return ParsedName {
            family: parts[0].to_string(),
            given: String::new(),
        };
    }
    let family = parts[parts.len() - 1].to_string();
    let given = parts[..parts.len() - 1].join(" ");
    ParsedName { family, given }
}

fn initial_given_names(given: &str) -> String {
    if given.trim().is_empty() {
        return String::new();
    }
    let inits: Vec<String> = given
        .split(|c: char| c.is_whitespace() || c == '-')
        .filter(|part| !part.is_empty())
        .map(|part| {
            let ch = part.chars().next().unwrap().to_ascii_uppercase();
            format!("{}.", ch)
        })
        .collect();
    inits.join(" ")
}

fn normalize_doi_url(doi: &str) -> String {
    let trimmed = doi.trim();
    const PREFIX: &str = "doi.org/";
    if let Some(idx) = trimmed.find(PREFIX) {
        format!("https://{}", &trimmed[idx..])
    } else {
        format!("https://doi.org/{}", trimmed)
    }
}

fn clean_double_dots(mut s: String) -> String {
    while s.contains("..") {
        s = s.replace("..", ".");
    }
    s
}
