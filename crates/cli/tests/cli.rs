// SPDX-License-Identifier: AGPL-3.0-or-later
use assert_cmd::Command;
use assert_cmd::cargo::cargo_bin_cmd;
use predicates::prelude::*;
use std::fs;

const CODE: &str = r#"
#include <stdio.h>
int twice(int x) { return 2 * x; }
int main() {
  int n;
  scanf("%d", &n);
  if (n > 0) printf("%d\n", twice(n));
  return 0;
}
"#;

fn cmd() -> Command {
    cargo_bin_cmd!("c2flowch")
}

#[test]
fn parse_then_render_every_format() {
    let dir = tempfile::tempdir().unwrap();
    let c = dir.path().join("prog.c");
    fs::write(&c, CODE).unwrap();

    cmd()
        .args(["parse", c.to_str().unwrap(), "--lang", "es"])
        .assert()
        .success();
    let yaml = dir.path().join("prog.yaml");
    let text = fs::read_to_string(&yaml).unwrap();
    assert!(text.contains("io: Leer n"), "{text}");
    assert!(text.contains("name: twice"), "{text}");

    cmd()
        .args(["render", yaml.to_str().unwrap()])
        .assert()
        .success()
        .stdout(
            predicate::str::contains("Inicio").and(predicate::str::contains("Retornar: 2 * x")),
        );

    let svg = dir.path().join("prog.svg");
    cmd()
        .args([
            "render",
            yaml.to_str().unwrap(),
            "-f",
            "svg",
            "-o",
            svg.to_str().unwrap(),
        ])
        .assert()
        .success();
    assert!(fs::read_to_string(&svg).unwrap().starts_with("<svg"));

    let png = dir.path().join("prog.png");
    cmd()
        .args([
            "render",
            yaml.to_str().unwrap(),
            "-f",
            "png",
            "-o",
            png.to_str().unwrap(),
        ])
        .assert()
        .success();
    assert_eq!(&fs::read(&png).unwrap()[..4], b"\x89PNG");
}

#[test]
fn output_extension_picks_the_format() {
    let dir = tempfile::tempdir().unwrap();
    let c = dir.path().join("prog.c");
    fs::write(&c, CODE).unwrap();
    cmd()
        .args(["parse", c.to_str().unwrap()])
        .assert()
        .success();
    let yaml = dir.path().join("prog.yaml");

    let out = |name: &str, extra: &[&str]| {
        let path = dir.path().join(name);
        cmd()
            .args([
                "render",
                yaml.to_str().unwrap(),
                "-o",
                path.to_str().unwrap(),
            ])
            .args(extra)
            .assert()
            .success();
        fs::read(&path).unwrap()
    };
    assert!(out("a.svg", &[]).starts_with(b"<svg"));
    assert_eq!(&out("a.PNG", &[])[..4], b"\x89PNG");
    // `-f` wins over the extension; another extension is text.
    assert!(!out("b.svg", &["-f", "ascii"]).starts_with(b"<svg"));
    assert!(!out("a.txt", &[]).starts_with(b"<svg"));
}

#[test]
fn color_follows_the_flag() {
    let dir = tempfile::tempdir().unwrap();
    let c = dir.path().join("prog.c");
    fs::write(&c, CODE).unwrap();
    cmd()
        .args(["parse", c.to_str().unwrap()])
        .assert()
        .success();
    let yaml = dir.path().join("prog.yaml");
    let yaml = yaml.to_str().unwrap();
    let out = |args: &[&str]| {
        let o = cmd().arg("render").arg(yaml).args(args).output().unwrap();
        assert!(o.status.success());
        String::from_utf8(o.stdout).unwrap()
    };
    // Standard output is a pipe here, so `auto` does not color.
    let plain = out(&[]);
    assert!(!plain.contains('\x1b'), "{plain}");
    assert_eq!(out(&["--color", "never"]), plain);
    let color = out(&["--color", "always"]);
    assert!(color.contains("\x1b[32m("), "{color}");
    // NO_COLOR only changes `auto`.
    let o = cmd()
        .env("NO_COLOR", "1")
        .args(["render", yaml, "--color", "always"])
        .output()
        .unwrap();
    assert_eq!(String::from_utf8(o.stdout).unwrap(), color);
    cmd()
        .args(["render", yaml, "--color", "sometimes"])
        .assert()
        .failure();
}

#[test]
fn split_writes_one_file_per_function() {
    let dir = tempfile::tempdir().unwrap();
    let c = dir.path().join("prog.c");
    fs::write(&c, CODE).unwrap();
    cmd()
        .args(["parse", c.to_str().unwrap()])
        .assert()
        .success();
    let out = dir.path().join("flow.txt");
    cmd()
        .args([
            "render",
            "-s",
            "-o",
            out.to_str().unwrap(),
            dir.path().join("prog.yaml").to_str().unwrap(),
        ])
        .assert()
        .success();
    assert!(fs::read_to_string(&out).unwrap().contains("Start"));
    assert!(
        fs::read_to_string(dir.path().join("flow-twice.txt"))
            .unwrap()
            .contains("Start: twice(x)")
    );
}

#[test]
fn warns_about_what_cannot_be_drawn() {
    let dir = tempfile::tempdir().unwrap();
    let yaml = dir.path().join("p.yaml");
    fs::write(
        &yaml,
        "title: p\nfunctions:\n- name: main\n  entry: true\n  body:\n  - goto: nowhere\n",
    )
    .unwrap();
    cmd()
        .args(["render", yaml.to_str().unwrap()])
        .assert()
        .success()
        .stderr(predicate::str::contains("goto nowhere"));
}

#[test]
fn parses_several_files() {
    let dir = tempfile::tempdir().unwrap();
    let main = dir.path().join("main.c");
    let lib = dir.path().join("lib.c");
    fs::write(
        &main,
        "int twice(int x);\nint main() { int y = twice(2); return y; }\n",
    )
    .unwrap();
    fs::write(
        &lib,
        "int twice(int x) { return 2 * x; }\nint bad() { x = ; }\n",
    )
    .unwrap();
    cmd()
        .args(["parse", main.to_str().unwrap(), lib.to_str().unwrap()])
        .assert()
        .success()
        .stderr(predicate::str::contains(format!(
            "warning: {}:line 2:",
            lib.display()
        )));
    let text = fs::read_to_string(dir.path().join("main.yaml")).unwrap();
    assert!(text.contains("title: main.c, lib.c"), "{text}");
    assert!(text.contains("name: twice"), "{text}");
    assert!(text.contains("call: y <- twice(2)"), "{text}");
}

#[test]
fn rejects_unknown_language() {
    cmd()
        .args(["parse", "x.c", "--lang", "fr"])
        .assert()
        .failure();
}

#[test]
fn dash_writes_to_standard_output() {
    let dir = tempfile::tempdir().unwrap();
    let c = dir.path().join("prog.c");
    fs::write(&c, CODE).unwrap();

    let out = cmd()
        .current_dir(dir.path())
        .args(["parse", "prog.c", "-o", "-"])
        .assert()
        .success()
        .stderr(predicate::str::contains("Saved").not())
        .get_output()
        .stdout
        .clone();
    let yaml = String::from_utf8(out).unwrap();
    assert!(yaml.contains("name: twice"), "{yaml}");
    assert!(!dir.path().join("-").exists());
    assert!(!dir.path().join("prog.yaml").exists());

    fs::write(dir.path().join("prog.yaml"), &yaml).unwrap();
    cmd()
        .current_dir(dir.path())
        .args(["render", "prog.yaml", "-o", "-", "--color", "never"])
        .assert()
        .success()
        .stdout(predicate::str::contains("Start"));
    assert!(!dir.path().join("-").exists());
}

#[test]
fn draws_preprocessor_conditions_in_a_function_as_decisions() {
    let dir = tempfile::tempdir().unwrap();
    let c = dir.path().join("p.c");
    fs::write(
        &c,
        "int main() {\n#ifdef DEBUG\n  puts(\"debug\");\n#endif\n  return 0;\n}\n",
    )
    .unwrap();
    cmd()
        .args(["parse", c.to_str().unwrap(), "-o", "-"])
        .assert()
        .success()
        .stdout(predicate::str::contains("cond: '#ifdef DEBUG'"))
        .stderr(predicate::str::contains("#if").not());
}

#[test]
fn render_of_c_source_says_to_parse_it_first() {
    let dir = tempfile::tempdir().unwrap();
    let c = dir.path().join("prog.c");
    fs::write(&c, CODE).unwrap();
    cmd()
        .args(["render", c.to_str().unwrap()])
        .assert()
        .failure()
        .stderr(predicate::str::contains("is C source"))
        .stderr(predicate::str::contains("c2flowch parse"));
}
