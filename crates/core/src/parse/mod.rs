// SPDX-License-Identifier: AGPL-3.0-or-later
//! C source -> structured IR, using the tree-sitter C grammar.

mod text;

use crate::detail;
use crate::i18n::Language;
use crate::ir::{Case, Function, Program, Stmt};
use anyhow::{Context, Result};
use std::collections::{HashMap, HashSet, VecDeque};
use text::{Text, callee, named_children};
use tree_sitter::{Node, Parser};

/// Options of [`parse`].
#[derive(Debug, Clone)]
pub struct ParseOptions {
    /// Title of the program, usually the file name.
    pub title: String,
    /// Level of detail, from 1 (function calls only) to 5 (every statement).
    pub level: u8,
    /// Language of the labels that c2flowch adds to the text.
    pub lang: Language,
}

impl Default for ParseOptions {
    fn default() -> Self {
        Self {
            title: String::new(),
            level: 3,
            lang: Language::En,
        }
    }
}

/// Something in the source that c2flowch could not draw faithfully.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Warning {
    /// Name of the source the line belongs to ([`Source::name`]; the
    /// title for [`parse`]).
    pub file: String,
    /// 1-based source line.
    pub line: usize,
    /// Description of the problem.
    pub message: String,
}

impl std::fmt::Display for Warning {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "line {}: {}", self.line, self.message)
    }
}

/// One C source file given to [`parse_files`].
#[derive(Debug, Clone, Copy)]
pub struct Source<'a> {
    /// Name used in warnings, usually the path of the file.
    pub name: &'a str,
    /// Source code of the file.
    pub code: &'a str,
}

/// Result of [`parse`].
#[derive(Debug, Clone)]
pub struct Parsed {
    /// The program that was read.
    pub program: Program,
    /// Everything that could not be drawn faithfully, in source order.
    pub warnings: Vec<Warning>,
}

struct FunctionDef<'t> {
    name: String,
    params: Vec<String>,
    body: Node<'t>,
    /// Index of the source that defines it.
    file: usize,
}

/// Parses C source code into a [`Program`].
///
/// With a `main` function, the program starts with `main`, followed by the
/// functions it calls (breadth first, in call order), followed by any
/// other function of the file. Without `main`, functions keep their order
/// in the file.
pub fn parse(code: &str, opts: &ParseOptions) -> Result<Parsed> {
    parse_files(
        &[Source {
            name: &opts.title,
            code,
        }],
        opts,
    )
}

/// Parses several C source files of one program into a single [`Program`],
/// as [`parse`] does for one file: a call to a function defined in any of
/// the files is a call symbol, and every function gets its own flowchart.
/// Functions keep the order of [`parse`], with the files in the order
/// given; the file-scope variables of every file are drawn in `main`.
///
/// When two files define a function with the same name (for example two
/// `static` helpers), only the first one is kept, with a warning.
pub fn parse_files(sources: &[Source], opts: &ParseOptions) -> Result<Parsed> {
    let mut parser = Parser::new();
    parser
        .set_language(&tree_sitter_c::LANGUAGE.into())
        .context("loading the C grammar")?;
    let mut trees = Vec::new();
    for s in sources {
        trees.push(
            parser
                .parse(s.code, None)
                .with_context(|| format!("parsing {}", s.name))?,
        );
    }

    let mut warnings = Vec::new();
    let mut defs = Vec::new();
    let mut global_decls = Vec::new();
    for (file, (s, tree)) in sources.iter().zip(&trees).enumerate() {
        let root = tree.root_node();
        syntax_errors(root, s.code, s.name, &mut warnings);
        let mut found = Vec::new();
        let mut decls = Vec::new();
        collect_functions(root, s.code, file, &mut found, &mut decls);
        global_decls.extend(decls.into_iter().map(|d| (file, d)));
        for def in found {
            if let Some(first) = defs.iter().find(|d: &&FunctionDef| d.name == def.name) {
                warnings.push(Warning {
                    file: s.name.to_string(),
                    line: def.body.start_position().row + 1,
                    message: format!(
                        "function `{}` is already defined in {}; this one is skipped",
                        def.name, sources[first.file].name
                    ),
                });
            } else {
                defs.push(def);
            }
        }
    }
    let known: HashSet<String> = defs.iter().map(|d| d.name.clone()).collect();

    let order = function_order(&defs, sources, &known);
    let mut conv = Converter {
        text: Text {
            src: "",
            words: opts.lang.words(),
        },
        file: "",
        known: &known,
        warnings,
    };

    let mut globals = Vec::new();
    for (file, d) in global_decls {
        conv.open(&sources[file]);
        conv.declaration(d, &mut globals);
    }
    let globals = detail::apply(globals, opts.level);

    let mut functions = Vec::new();
    for i in order {
        let def = &defs[i];
        conv.open(&sources[def.file]);
        let body = conv.block(def.body);
        functions.push(Function {
            name: def.name.clone(),
            params: def.params.clone(),
            entry: def.name == "main",
            body: detail::apply(body, opts.level),
        });
    }

    let mut warnings = conv.warnings;
    let file_index = |w: &Warning| sources.iter().position(|s| s.name == w.file);
    warnings.sort_by_key(|w| (file_index(w), w.line));
    warnings.dedup();
    Ok(Parsed {
        program: Program {
            title: opts.title.clone(),
            lang: opts.lang,
            globals,
            functions,
        },
        warnings,
    })
}

/// The range of a GNU `case 1 ... 5:` label, as written. tree-sitter-c
/// reads it as a value next to a syntax error.
fn case_range(case: Node, src: &str) -> Option<String> {
    if case.kind() != "case_statement" || !case.has_error() {
        return None;
    }
    let mut c = case.walk();
    let colon = case.children(&mut c).find(|n| n.kind() == ":")?;
    let start = case.start_byte() + "case".len();
    let text = src.get(start..colon.start_byte())?;
    let (low, high) = text.split_once("...")?;
    let tidy = |t: &str| t.split_whitespace().collect::<Vec<_>>().join(" ");
    Some(format!("{} ... {}", tidy(low), tidy(high)))
}

/// The `(c)` of `switch (c) case 7: ...`, a `switch` without braces.
/// tree-sitter-c only reads a braced body, so it leaves `switch (c)` in a
/// syntax error and the `case` that follows as the next statement.
fn braceless_switch(n: Node) -> Option<Node> {
    if !n.is_error() || n.child(0)?.kind() != "switch" || n.child_count() != 2 {
        return None;
    }
    let expr = n.child(1)?;
    (expr.kind() == "parenthesized_expression" && !expr.has_error()).then_some(expr)
}

fn syntax_errors(root: Node, src: &str, file: &str, out: &mut Vec<Warning>) {
    if !root.has_error() {
        return;
    }
    let mut stack = vec![root];
    while let Some(n) = stack.pop() {
        if n.is_error() && n.parent().and_then(|p| case_range(p, src)).is_some() {
            continue;
        }
        if braceless_switch(n).is_some() {
            continue;
        }
        if n.is_error() || n.is_missing() {
            out.push(Warning {
                file: file.to_string(),
                line: n.start_position().row + 1,
                message: if n.is_missing() {
                    format!("syntax error: missing `{}`", n.kind())
                } else {
                    "syntax error: this part of the code is skipped".to_string()
                },
            });
            continue;
        }
        if n.has_error() {
            let mut c = n.walk();
            stack.extend(n.children(&mut c));
        }
    }
}

/// Function definitions and variable declarations at file level, also
/// inside `#if` blocks.
fn collect_functions<'t>(
    n: Node<'t>,
    src: &str,
    file: usize,
    out: &mut Vec<FunctionDef<'t>>,
    globals: &mut Vec<Node<'t>>,
) {
    let mut c = n.walk();
    for child in n.named_children(&mut c) {
        match child.kind() {
            "function_definition" => {
                let Some(body) = child.child_by_field_name("body") else {
                    continue;
                };
                let Some(fd) = child
                    .child_by_field_name("declarator")
                    .and_then(function_declarator)
                else {
                    continue;
                };
                let Some(name) = fd.child_by_field_name("declarator").and_then(declared_name)
                else {
                    continue;
                };
                let params = fd
                    .child_by_field_name("parameters")
                    .map(|p| {
                        named_children(p)
                            .into_iter()
                            .filter_map(|p| match p.kind() {
                                // K&R: `int old(a, b) int a; char *b; { ... }`
                                "identifier" => Some(p),
                                _ => p.child_by_field_name("declarator").and_then(declared_name),
                            })
                            .map(|n| src[n.byte_range()].to_string())
                            .collect()
                    })
                    .unwrap_or_default();
                out.push(FunctionDef {
                    name: src[name.byte_range()].to_string(),
                    params,
                    body,
                    file,
                });
            }
            // `extern` only refers to a variable defined elsewhere.
            "declaration" if !is_extern(child, src) => globals.push(child),
            k if k.starts_with("preproc_") => collect_functions(child, src, file, out, globals),
            _ => {}
        }
    }
}

fn is_extern(n: Node, src: &str) -> bool {
    named_children(n)
        .iter()
        .any(|c| c.kind() == "storage_class_specifier" && &src[c.byte_range()] == "extern")
}

/// The innermost function declarator, the one that holds the name: in
/// `int (*pick(int w))(int)` it is `pick(int w)`, not the returned
/// `(*...)(int)`.
fn function_declarator(mut n: Node) -> Option<Node> {
    let mut found = None;
    loop {
        if n.kind() == "function_declarator" {
            found = Some(n);
        }
        let next = match n.kind() {
            "parenthesized_declarator" => named_children(n).into_iter().next(),
            _ => n.child_by_field_name("declarator"),
        };
        match next {
            Some(d) => n = d,
            None => return found,
        }
    }
}

/// The identifier inside a declarator such as `*p`, `a[10]` or `(*f)(int)`.
fn declared_name(mut n: Node) -> Option<Node> {
    loop {
        match n.kind() {
            "identifier" | "field_identifier" => return Some(n),
            "parenthesized_declarator" => n = named_children(n).into_iter().next()?,
            _ => n = n.child_by_field_name("declarator")?,
        }
    }
}

/// Indices into `defs`: main, what it calls (breadth first), the rest.
fn function_order(defs: &[FunctionDef], sources: &[Source], known: &HashSet<String>) -> Vec<usize> {
    let index: HashMap<&str, usize> = defs
        .iter()
        .enumerate()
        .map(|(i, d)| (d.name.as_str(), i))
        .collect();
    let mut order = Vec::new();
    let mut seen = HashSet::new();
    if let Some(&main) = index.get("main") {
        let mut queue = VecDeque::from([main]);
        seen.insert(main);
        while let Some(i) = queue.pop_front() {
            order.push(i);
            let mut calls = Vec::new();
            collect_calls(defs[i].body, sources[defs[i].file].code, known, &mut calls);
            for name in calls {
                let j = index[name.as_str()];
                if seen.insert(j) {
                    queue.push_back(j);
                }
            }
        }
    }
    for i in 0..defs.len() {
        if seen.insert(i) {
            order.push(i);
        }
    }
    order
}

/// Calls to functions of the program, in source order.
fn collect_calls(n: Node, src: &str, known: &HashSet<String>, out: &mut Vec<String>) {
    if let Some(name) = callee(n, src)
        && known.contains(name)
    {
        out.push(name.to_string());
    }
    let mut c = n.walk();
    for child in n.children(&mut c) {
        collect_calls(child, src, known, out);
    }
}

struct Converter<'a> {
    text: Text<'a>,
    /// Name of the source being converted, for warnings.
    file: &'a str,
    known: &'a HashSet<String>,
    warnings: Vec<Warning>,
}

impl<'a> Converter<'a> {
    fn open(&mut self, source: &Source<'a>) {
        self.text.src = source.code;
        self.file = source.name;
    }

    fn warn(&mut self, n: Node, message: impl Into<String>) {
        self.warnings.push(Warning {
            file: self.file.to_string(),
            line: n.start_position().row + 1,
            message: message.into(),
        });
    }

    fn calls_known(&self, n: Node) -> bool {
        let mut calls = Vec::new();
        collect_calls(n, self.text.src, self.known, &mut calls);
        !calls.is_empty()
    }

    fn block(&mut self, n: Node) -> Vec<Stmt> {
        let mut out = Vec::new();
        self.stmt(n, &mut out);
        out
    }

    fn stmt(&mut self, n: Node, out: &mut Vec<Stmt>) {
        match n.kind() {
            "compound_statement" => {
                let mut children = named_children(n).into_iter();
                while let Some(child) = children.next() {
                    match braceless_switch(child) {
                        Some(expr) => self.braceless_switch(expr, children.next(), out),
                        None => self.stmt(child, out),
                    }
                }
            }
            "expression_statement" => {
                if let Some(e) = named_children(n).first() {
                    self.expression(*e, out);
                }
            }
            "declaration" => self.declaration(n, out),
            "if_statement" => {
                let cond = self.condition(n);
                let then = n
                    .child_by_field_name("consequence")
                    .map(|c| self.block(c))
                    .unwrap_or_default();
                let otherwise = n
                    .child_by_field_name("alternative")
                    .map(|alt| {
                        let mut v = Vec::new();
                        for s in named_children(alt) {
                            self.stmt(s, &mut v);
                        }
                        v
                    })
                    .unwrap_or_default();
                out.push(Stmt::If {
                    cond,
                    then,
                    otherwise,
                });
            }
            "while_statement" => {
                let cond = self.condition(n);
                let body = self.body(n);
                out.push(Stmt::While { cond, body });
            }
            "do_statement" => {
                let cond = self.condition(n);
                let body = self.body(n);
                out.push(Stmt::DoWhile { body, cond });
            }
            "for_statement" => self.for_statement(n, out),
            "switch_statement" => self.switch(n, out),
            "break_statement" => out.push(Stmt::Break),
            "continue_statement" => out.push(Stmt::Continue),
            "return_statement" => {
                let value = named_children(n).first().map(|v| self.text.expr(*v));
                out.push(Stmt::Return(value));
            }
            "goto_statement" => {
                if let Some(l) = n.child_by_field_name("label") {
                    out.push(Stmt::Goto(self.text.raw(l)));
                }
            }
            "labeled_statement" => {
                let label = n.child_by_field_name("label");
                if let Some(l) = label {
                    out.push(Stmt::Label(self.text.raw(l)));
                }
                for child in named_children(n) {
                    if Some(child) != label {
                        self.stmt(child, out);
                    }
                }
            }
            "attributed_statement" => {
                for child in named_children(n) {
                    if child.kind() != "attribute_declaration" {
                        self.stmt(child, out);
                    }
                }
            }
            "preproc_if" | "preproc_ifdef" => out.push(self.preproc(n)),
            // Type definitions and preprocessor lines do not change the flow.
            "type_definition" | "struct_specifier" | "union_specifier" | "enum_specifier" => {}
            k if k.starts_with("preproc_") => {}
            "ERROR" => {}
            k => {
                self.warn(
                    n,
                    format!("unsupported statement `{k}`, drawn as plain text"),
                );
                out.push(Stmt::Process(self.text.raw(n)));
            }
        }
    }

    /// `#if`, `#ifdef` or `#elif` inside a function, drawn as a decision
    /// whose condition keeps the directive: `#ifdef DEBUG`.
    fn preproc(&mut self, n: Node) -> Stmt {
        let directive: String = n
            .child(0)
            .map(|d| self.text.raw(d))
            .unwrap_or_default()
            .split_whitespace()
            .collect();
        let test = match n.child_by_field_name("name") {
            Some(name) => self.text.raw(name),
            None => n
                .child_by_field_name("condition")
                .map(|c| self.text.condition(c))
                .unwrap_or_default(),
        };
        let skip: Vec<Node> = ["name", "condition", "alternative"]
            .iter()
            .filter_map(|f| n.child_by_field_name(f))
            .collect();
        let mut then = Vec::new();
        for child in named_children(n) {
            if !skip.contains(&child) {
                self.stmt(child, &mut then);
            }
        }
        let otherwise = match n.child_by_field_name("alternative") {
            Some(alt) if alt.kind() == "preproc_else" => {
                let mut v = Vec::new();
                for child in named_children(alt) {
                    self.stmt(child, &mut v);
                }
                v
            }
            Some(alt) => vec![self.preproc(alt)],
            None => Vec::new(),
        };
        Stmt::If {
            cond: format!("{directive} {test}"),
            then,
            otherwise,
        }
    }

    fn condition(&self, n: Node) -> String {
        n.child_by_field_name("condition")
            .map(|c| self.text.condition(c))
            .unwrap_or_default()
    }

    fn body(&mut self, n: Node) -> Vec<Stmt> {
        n.child_by_field_name("body")
            .map(|b| self.block(b))
            .unwrap_or_default()
    }

    /// An expression used as a statement. `a = 1, b = 2;` gives two.
    fn expression(&mut self, e: Node, out: &mut Vec<Stmt>) {
        if e.kind() == "comma_expression" {
            for part in ["left", "right"] {
                if let Some(p) = e.child_by_field_name(part) {
                    self.expression(p, out);
                }
            }
            return;
        }
        // `(void)name;` only silences an "unused" warning: nothing happens.
        if e.kind() == "cast_expression"
            && e.child_by_field_name("type")
                .is_some_and(|t| self.text.raw(t).trim() == "void")
            && e.child_by_field_name("value")
                .is_some_and(|v| v.kind() == "identifier")
        {
            return;
        }
        // `ok ? puts("yes") : puts("no");` chooses what runs, as an `if`.
        if e.kind() == "conditional_expression"
            && let (Some(c), Some(t), Some(f)) = (
                e.child_by_field_name("condition"),
                e.child_by_field_name("consequence"),
                e.child_by_field_name("alternative"),
            )
        {
            let mut then = Vec::new();
            let mut otherwise = Vec::new();
            self.expression(t, &mut then);
            self.expression(f, &mut otherwise);
            out.push(Stmt::If {
                cond: self.text.condition(c),
                then,
                otherwise,
            });
            return;
        }
        if let Some(io) = self.text.io(e, None) {
            out.push(Stmt::Io(io));
            return;
        }
        if e.kind() == "assignment_expression"
            && let (Some(l), Some(r)) = (
                e.child_by_field_name("left"),
                e.child_by_field_name("right"),
            )
            && e.child_by_field_name("operator")
                .is_some_and(|o| self.text.raw(o) == "=")
            && let Some(io) = self.text.io(r, Some(&self.text.expr(l)))
        {
            out.push(Stmt::Io(io));
            return;
        }
        let label = self.text.statement(e);
        out.push(if self.calls_known(e) {
            Stmt::Call(label)
        } else {
            Stmt::Process(label)
        });
    }

    fn declaration(&mut self, n: Node, out: &mut Vec<Stmt>) {
        let ty = n.child_by_field_name("type").map(|t| self.text.raw(t));
        let mut c = n.walk();
        let declarators: Vec<Node> = n.children_by_field_name("declarator", &mut c).collect();
        let mut plain = Vec::new();
        let flush = |plain: &mut Vec<String>, out: &mut Vec<Stmt>| {
            if !plain.is_empty() {
                let names = plain.join(", ");
                out.push(Stmt::Prep(match &ty {
                    Some(t) => format!("{t} {names}"),
                    None => names,
                }));
                plain.clear();
            }
        };
        for d in declarators {
            match d.kind() {
                "init_declarator" => {
                    flush(&mut plain, out);
                    let (Some(target), Some(value)) = (
                        d.child_by_field_name("declarator"),
                        d.child_by_field_name("value"),
                    ) else {
                        continue;
                    };
                    let name = declared_name(target)
                        .map_or_else(|| self.text.raw(target), |t| self.text.raw(t));
                    if let Some(io) = self.text.io(value, Some(&name)) {
                        out.push(Stmt::Io(io));
                        continue;
                    }
                    let label = format!("{name} <- {}", self.text.expr(value));
                    out.push(if self.calls_known(value) {
                        Stmt::Call(label)
                    } else {
                        Stmt::Process(label)
                    });
                }
                // A prototype declares nothing that runs.
                "function_declarator" => {}
                _ => plain.push(self.text.raw(d)),
            }
        }
        flush(&mut plain, out);
    }

    fn for_statement(&mut self, n: Node, out: &mut Vec<Stmt>) {
        let lines = |conv: &mut Self, node: Option<Node>| -> Option<String> {
            let node = node?;
            let mut stmts = Vec::new();
            if node.kind() == "declaration" {
                conv.declaration(node, &mut stmts);
            } else {
                conv.expression(node, &mut stmts);
            }
            let texts: Vec<String> = stmts
                .into_iter()
                .filter_map(|s| match s {
                    Stmt::Process(t) | Stmt::Io(t) | Stmt::Call(t) | Stmt::Prep(t) => Some(t),
                    _ => None,
                })
                .collect();
            (!texts.is_empty()).then(|| texts.join("\n"))
        };
        let init = lines(self, n.child_by_field_name("initializer"));
        let update = lines(self, n.child_by_field_name("update"));
        let cond = n
            .child_by_field_name("condition")
            .map(|c| self.text.condition(c));
        let body = self.body(n);
        out.push(Stmt::For {
            init,
            cond,
            update,
            body,
        });
    }

    /// `switch (c) case 7: return 7;`: the body is the one statement after
    /// the label. tree-sitter-c puts the statements that follow the
    /// `switch` in the same `case`, so they go back to `out` after it.
    fn braceless_switch(&mut self, expr: Node, body: Option<Node>, out: &mut Vec<Stmt>) {
        let expr = self.text.condition(expr);
        let Some(body) = body else {
            out.push(Stmt::Switch {
                expr,
                cases: Vec::new(),
            });
            return;
        };
        if body.kind() != "case_statement" {
            self.warn(body, "statement before the first `case` is never run");
            out.push(Stmt::Switch {
                expr,
                cases: Vec::new(),
            });
            return;
        }
        let value = body.child_by_field_name("value");
        let mut case = Case {
            values: Vec::new(),
            default: false,
            body: Vec::new(),
        };
        self.case_label(body, value, &mut case);
        let mut rest = named_children(body)
            .into_iter()
            .filter(|s| Some(*s) != value);
        if let Some(s) = rest.next() {
            self.stmt(s, &mut case.body);
        }
        out.push(Stmt::Switch {
            expr,
            cases: vec![case],
        });
        for s in rest {
            self.stmt(s, out);
        }
    }

    fn case_label(&mut self, label: Node, value: Option<Node>, case: &mut Case) {
        match (case_range(label, self.text.src), value) {
            (Some(range), _) => case.values.push(range),
            (None, Some(v)) => case.values.push(self.text.expr(v)),
            (None, None) => case.default = true,
        }
    }

    fn switch(&mut self, n: Node, out: &mut Vec<Stmt>) {
        let expr = self.condition(n);
        let mut cases: Vec<Case> = Vec::new();
        if let Some(body) = n.child_by_field_name("body") {
            for child in named_children(body) {
                if child.kind() != "case_statement" {
                    self.warn(child, "statement before the first `case` is never run");
                    continue;
                }
                let value = child.child_by_field_name("value");
                // Labels without statements share the body of the next label.
                let case = match cases.last_mut() {
                    Some(last) if last.body.is_empty() => last,
                    _ => {
                        cases.push(Case {
                            values: Vec::new(),
                            default: false,
                            body: Vec::new(),
                        });
                        cases.last_mut().expect("just pushed")
                    }
                };
                self.case_label(child, value, case);
                let mut stmts = Vec::new();
                for s in named_children(child) {
                    if Some(s) != value {
                        self.stmt(s, &mut stmts);
                    }
                }
                cases.last_mut().expect("not empty").body = stmts;
            }
        }
        out.push(Stmt::Switch { expr, cases });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn labels(code: &str) -> Vec<Stmt> {
        let opts = ParseOptions {
            level: 5,
            ..Default::default()
        };
        let p = parse(code, &opts).unwrap();
        p.program.functions[0].body.clone()
    }

    fn one(stmt: &str) -> Stmt {
        let mut v = labels(&format!("int main() {{ {stmt} }}"));
        assert_eq!(v.len(), 1, "{v:?}");
        v.remove(0)
    }

    #[test]
    fn assignments() {
        assert_eq!(one("x = y * z;"), Stmt::Process("x <- y * z".into()));
        assert_eq!(one("x += 2;"), Stmt::Process("x <- x + 2".into()));
        assert_eq!(one("x *= a + b;"), Stmt::Process("x <- x * (a + b)".into()));
        assert_eq!(one("i++;"), Stmt::Process("i <- i + 1".into()));
        assert_eq!(one("--i;"), Stmt::Process("i <- i - 1".into()));
        assert_eq!(one("a = b == 3;"), Stmt::Process("a <- b = 3".into()));
        assert_eq!(one("arr[i++] = 0;"), Stmt::Process("arr[i++] <- 0".into()));
        assert_eq!(one("p->next = *q;"), Stmt::Process("p.next <- q".into()));
        assert_eq!(one("x = (float) y;"), Stmt::Process("x <- y".into()));
    }

    #[test]
    fn declarations() {
        assert_eq!(
            labels("int main() { int a = 1, b, *p = &a; }"),
            vec![
                Stmt::Process("a <- 1".into()),
                Stmt::Prep("int b".into()),
                Stmt::Process("p <- &a".into()),
            ]
        );
        assert_eq!(
            one(r#"char *s = "int x = 5; printf(";"#),
            Stmt::Process(r#"s <- "int x = 5; printf(""#.into())
        );
    }

    #[test]
    fn globals_are_file_scope_declarations() {
        let opts = ParseOptions {
            level: 5,
            ..Default::default()
        };
        let code = "int n = 1, m;\nint f(int);\n#ifdef X\nchar c;\n#endif\nint main() { int k; }";
        let p = parse(code, &opts).unwrap().program;
        assert_eq!(
            p.globals,
            vec![
                Stmt::Process("n <- 1".into()),
                Stmt::Prep("int m".into()),
                Stmt::Prep("char c".into()),
            ]
        );
        assert_eq!(p.functions[0].body, vec![Stmt::Prep("int k".into())]);
        let yaml = p.to_yaml().unwrap();
        assert_eq!(Program::from_yaml(&yaml).unwrap(), p);
    }

    #[test]
    fn input_output() {
        assert_eq!(
            one(r#"printf("Value: %d, %5.2f%%\n", x, y);"#),
            Stmt::Io(r#"Print "Value: ", x, ", ", y, "%""#.into())
        );
        assert_eq!(one(r#"puts("Hi\n");"#), Stmt::Io(r#"Print "Hi""#.into()));
        assert_eq!(
            one(r#"scanf("%d %d", &a, &b);"#),
            Stmt::Io("Read a, b".into())
        );
        assert_eq!(one("c = getchar();"), Stmt::Io("Read c".into()));
        assert_eq!(one("fgets(buf, 10, stdin);"), Stmt::Io("Read buf".into()));
        assert_eq!(one(r#"printf("\n");"#), Stmt::Io(r#"Print """#.into()));
    }

    #[test]
    fn conditions() {
        let cond = |c: &str| match one(&format!("if ({c}) {{}}")) {
            Stmt::If { cond, .. } => cond,
            s => panic!("{s:?}"),
        };
        assert_eq!(cond("a == b && c != d"), "a = b and c != d");
        assert_eq!(cond("strcmp(s, \"x\") == 0"), "s = \"x\"");
        assert_eq!(cond("!strcmp(s, t)"), "s = t");
        assert_eq!(cond("strcmp(s, t)"), "s != t");
        assert_eq!(cond("0 < strcmp(s, t)"), "s > t");
        assert_eq!(cond("!(x <= 3)"), "not (x <= 3)");
    }

    #[test]
    fn calls_match_whole_names() {
        let p = parse(
            "int sum(int a, int b) { return a + b; }\n\
             int checksum(int x) { return x; }\n\
             int main() { int r = checksum(5); return 0; }",
            &ParseOptions::default(),
        )
        .unwrap();
        let names: Vec<&str> = p
            .program
            .functions
            .iter()
            .map(|f| f.name.as_str())
            .collect();
        assert_eq!(names, ["main", "checksum", "sum"]);
        assert_eq!(
            p.program.functions[0].body[0],
            Stmt::Call("r <- checksum(5)".into())
        );
    }

    #[test]
    fn braceless_bodies_keep_their_statements() {
        assert_eq!(
            one("if (x > 2) x = 0; else y++;"),
            Stmt::If {
                cond: "x > 2".into(),
                then: vec![Stmt::Process("x <- 0".into())],
                otherwise: vec![Stmt::Process("y <- y + 1".into())],
            }
        );
        assert_eq!(
            one("while (x < 5) x++;"),
            Stmt::While {
                cond: "x < 5".into(),
                body: vec![Stmt::Process("x <- x + 1".into())],
            }
        );
    }

    #[test]
    fn switch_groups_labels() {
        let Stmt::Switch { cases, .. } =
            one("switch (x) { case 1: case 2: y = 2; break; default: y = 0; }")
        else {
            panic!()
        };
        assert_eq!(cases.len(), 2);
        assert_eq!(cases[0].values, ["1", "2"]);
        assert_eq!(cases[0].body.last(), Some(&Stmt::Break));
        assert!(cases[1].default);
    }

    #[test]
    fn address_of_is_kept_except_in_scanf() {
        assert_eq!(one("p = (char *)&d;"), Stmt::Process("p <- &d".into()));
        assert_eq!(one("x = *p;"), Stmt::Process("x <- p".into()));
        assert_eq!(one(r#"scanf("%d", &n);"#), Stmt::Io("Read n".into()));
    }

    #[test]
    fn call_through_a_function_pointer() {
        assert_eq!(
            one("r = (*fp)(3, 4);"),
            Stmt::Process("r <- fp(3, 4)".into())
        );
    }

    #[test]
    fn function_returning_a_function_pointer_keeps_its_parameters() {
        let p = parse(
            "int sq(int v) { return v * v; }\nint (*pick(int w))(int) { return sq; }",
            &ParseOptions::default(),
        )
        .unwrap();
        assert_eq!(p.program.functions[1].name, "pick");
        assert_eq!(p.program.functions[1].params, ["w"]);
    }

    #[test]
    fn conditional_expression_statement_is_a_decision() {
        assert_eq!(
            one("ok ? puts(\"yes\") : x++;"),
            Stmt::If {
                cond: "ok".into(),
                then: vec![Stmt::Io("Print \"yes\"".into())],
                otherwise: vec![Stmt::Process("x <- x + 1".into())],
            }
        );
    }

    #[test]
    fn preprocessor_conditions_are_decisions() {
        let body = labels(
            "int main() {\n#ifndef DEBUG\n  a();\n#elif LEVEL == 2\n  b();\n#else\n  c();\n#endif\n}\n",
        );
        assert_eq!(
            body,
            [Stmt::If {
                cond: "#ifndef DEBUG".into(),
                then: vec![Stmt::Process("a()".into())],
                otherwise: vec![Stmt::If {
                    cond: "#elif LEVEL = 2".into(),
                    then: vec![Stmt::Process("b()".into())],
                    otherwise: vec![Stmt::Process("c()".into())],
                }],
            }]
        );
    }

    #[test]
    fn line_break_inside_a_string_is_a_space() {
        assert_eq!(
            one(r#"printf("Hello\nWorld %d\n", r);"#),
            Stmt::Io(r#"Print "Hello World ", r"#.into())
        );
    }

    #[test]
    fn switch_without_braces_has_one_statement() {
        let code = "int main() { switch (c) case 7: return 7; return 0; }";
        let p = parse(code, &ParseOptions::default()).unwrap();
        assert_eq!(
            p.program.functions[0].body,
            vec![
                Stmt::Switch {
                    expr: "c".into(),
                    cases: vec![Case {
                        values: vec!["7".into()],
                        default: false,
                        body: vec![Stmt::Return(Some("7".into()))],
                    }],
                },
                Stmt::Return(Some("0".into())),
            ]
        );
        assert!(p.warnings.is_empty(), "{:?}", p.warnings);
    }

    #[test]
    fn switch_without_braces_or_case_never_runs_its_statement() {
        let code = "int main() { switch (c) x = 1; return 0; }";
        let p = parse(code, &ParseOptions::default()).unwrap();
        assert_eq!(
            p.program.functions[0].body,
            vec![
                Stmt::Switch {
                    expr: "c".into(),
                    cases: vec![],
                },
                Stmt::Return(Some("0".into())),
            ]
        );
        let messages: Vec<_> = p.warnings.iter().map(|w| w.message.as_str()).collect();
        assert_eq!(messages, ["statement before the first `case` is never run"]);
    }

    #[test]
    fn switch_keeps_case_ranges() {
        let code = "int main() { switch (x) { case 1 ... 5: y = 1; break; \
                    case 'a'  ...'z': y = 2; break; } }";
        let p = parse(code, &ParseOptions::default()).unwrap();
        assert!(p.warnings.is_empty(), "{:?}", p.warnings);
        let Stmt::Switch { cases, .. } = &p.program.functions[0].body[0] else {
            panic!()
        };
        assert_eq!(cases[0].values, ["1 ... 5"]);
        assert_eq!(cases[1].values, ["'a' ... 'z'"]);
        assert_eq!(cases[1].body.len(), 2);
    }

    #[test]
    fn labels_and_gotos() {
        assert_eq!(
            labels("int main() { again: x = x > 5 ? 0 : x + 1; if (x < 3) goto again; }"),
            vec![
                Stmt::Label("again".into()),
                Stmt::Process("x <- x > 5 ? 0 : x + 1".into()),
                Stmt::If {
                    cond: "x < 3".into(),
                    then: vec![Stmt::Goto("again".into())],
                    otherwise: vec![],
                },
            ]
        );
    }

    #[test]
    fn syntax_errors_are_reported() {
        let p = parse("int main() { x = ; }", &ParseOptions::default()).unwrap();
        assert!(!p.warnings.is_empty());
    }

    #[test]
    fn calls_into_other_files() {
        let main = "extern int total;\nint main() { total = add(1, 2); show(); }";
        let lib = "int total = 0;\nint add(int a, int b) { return a + b; }\n\
                   void show(void) { log_it(); }\nstatic void log_it(void) {}";
        let p = parse_files(
            &[
                Source {
                    name: "main.c",
                    code: main,
                },
                Source {
                    name: "lib.c",
                    code: lib,
                },
            ],
            &ParseOptions::default(),
        )
        .unwrap();
        let names: Vec<&str> = p
            .program
            .functions
            .iter()
            .map(|f| f.name.as_str())
            .collect();
        assert_eq!(names, ["main", "add", "show", "log_it"]);
        assert_eq!(
            p.program.functions[0].body,
            [
                Stmt::Call("total <- add(1, 2)".into()),
                Stmt::Call("show()".into())
            ]
        );
        // The extern declaration is not drawn, the definition is.
        assert_eq!(p.program.globals, [Stmt::Process("total <- 0".into())]);
        assert!(p.warnings.is_empty(), "{:?}", p.warnings);
    }

    #[test]
    fn duplicate_functions_keep_the_first() {
        let a = Source {
            name: "a.c",
            code: "static int f(void) { return 1; }",
        };
        let b = Source {
            name: "b.c",
            code: "\nstatic int f(void) { return 2; }\nint g(void) { x = ; }",
        };
        let p = parse_files(&[b, a], &ParseOptions::default()).unwrap();
        assert_eq!(p.program.functions.len(), 2);
        assert_eq!(
            p.program.functions[0].body,
            [Stmt::Return(Some("2".into()))]
        );
        let dup = p
            .warnings
            .iter()
            .find(|w| w.message.contains("already"))
            .unwrap();
        assert_eq!((dup.file.as_str(), dup.line), ("a.c", 1));
        // Warnings follow the order of the files.
        assert_eq!(p.warnings.last().unwrap().file, "a.c");
        let p = parse_files(&[a, b], &ParseOptions::default()).unwrap();
        assert_eq!(
            p.program.functions[0].body,
            [Stmt::Return(Some("1".into()))]
        );
        let dup = p
            .warnings
            .iter()
            .find(|w| w.message.contains("already"))
            .unwrap();
        assert_eq!((dup.file.as_str(), dup.line), ("b.c", 2));
        assert!(dup.message.contains("a.c"), "{dup}");
    }
}
