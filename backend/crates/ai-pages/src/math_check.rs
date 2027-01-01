//! Ce qui s'afficherait mal dans un texte écrit par un client MCP (#621) : formules que KaTeX refuserait, blocs mal
//! fermés ou inconnus. KaTeX ne tourne que dans le navigateur ; ce contrôle couvre les fautes courantes (commande
//! inconnue, accolade, `\left` ou environnement mal fermé), pas toute sa grammaire : il avertit, il ne refuse rien.
//! Mêmes règles de portée que l'éditeur (`editor/latex.ts`) : une macro vaut pour les formules qui la suivent.

use super::{is_fence, parse_markdown, Block, Inline};
use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;

/// Généré par `scripts/katex-commands.mjs`.
const LIST: &str = include_str!("katex_commands.txt");
const MAX_PROBLEMS: usize = 20;

struct Known {
    commands: HashSet<&'static str>,
    environments: HashSet<&'static str>,
    packages: HashMap<&'static str, Vec<&'static str>>,
}

fn known() -> &'static Known {
    static K: OnceLock<Known> = OnceLock::new();
    K.get_or_init(|| {
        let mut k = Known { commands: HashSet::new(), environments: HashSet::new(), packages: HashMap::new() };
        let mut part = "";
        for l in LIST.lines() {
            if let Some(title) = l.strip_prefix("# ") {
                part = title;
            } else if part == "environnements" {
                k.environments.insert(l);
            } else if let Some(p) = part.strip_prefix("paquet ") {
                k.packages.entry(p).or_default().push(l);
            } else {
                k.commands.insert(l);
            }
        }
        k
    })
}

/// Formules d'un texte, dans l'ordre de lecture.
fn formulas(blocks: &[Block], out: &mut Vec<String>) {
    fn inline(l: &[Inline], out: &mut Vec<String>) {
        out.extend(l.iter().filter_map(|i| if let Inline::Math(m) = i { Some(m.clone()) } else { None }));
    }
    for b in blocks {
        match b {
            Block::Heading(_, t) | Block::Para(t) => inline(t, out),
            Block::Bullet(items) | Block::Ordered(items) => items.iter().for_each(|i| formulas(i, out)),
            Block::Tasks(items) => items.iter().for_each(|(_, i)| formulas(i, out)),
            Block::Quote(b) | Block::Notice(_, b) => formulas(b, out),
            Block::Toggle(_, t, b) => {
                inline(t, out);
                formulas(b, out);
            }
            Block::Math(m) => out.push(m.clone()),
            Block::Table(rows) => rows.iter().flatten().for_each(|c| inline(c, out)),
            Block::Code(..) | Block::Rule | Block::Mermaid(_) | Block::D2(_) | Block::Graph(_) => {}
        }
    }
}

struct Scan<'a> {
    c: Vec<char>,
    i: usize,
    /// Macros définies jusqu'ici, celles de cette formule comprises.
    defined: &'a mut HashSet<String>,
}

impl Scan<'_> {
    fn spaces(&mut self) {
        while self.c.get(self.i).is_some_and(|c| c.is_whitespace()) {
            self.i += 1;
        }
    }
    /// Lettres qui suivent une barre oblique inversée (vide : un symbole, `\{`, `\\`…, déjà passé).
    fn word(&mut self) -> String {
        let from = self.i;
        while self.c.get(self.i).is_some_and(|c| c.is_ascii_alphabetic() || *c == '@') {
            self.i += 1;
        }
        if from == self.i {
            self.i += 1;
        }
        self.c[from..self.i.min(self.c.len())].iter().filter(|c| c.is_ascii_alphabetic() || **c == '@').collect()
    }
    /// `{texte}` simple.
    fn group(&mut self) -> Option<String> {
        self.spaces();
        if self.c.get(self.i) != Some(&'{') {
            return None;
        }
        let end = (self.i..self.c.len()).find(|j| self.c[*j] == '}')?;
        let s = self.c[self.i + 1..end].iter().collect();
        self.i = end + 1;
        Some(s)
    }

    /// Premier défaut de la formule.
    fn run(&mut self) -> Option<String> {
        let k = known();
        let (mut braces, mut lefts, mut envs): (i32, i32, Vec<String>) = (0, 0, vec![]);
        while self.i < self.c.len() {
            let ch = self.c[self.i];
            self.i += 1;
            match ch {
                '{' => braces += 1,
                '}' => {
                    braces -= 1;
                    if braces < 0 {
                        return Some("a closing } has no opening {".into());
                    }
                }
                '%' => {
                    while self.c.get(self.i).is_some_and(|c| *c != '\n') {
                        self.i += 1;
                    }
                }
                '&' if envs.is_empty() && braces == 0 => return Some("& is only allowed inside an environment such as aligned or pmatrix".into()),
                '\\' => {
                    let name = self.word();
                    match name.as_str() {
                        "" => {}
                        "newcommand" | "renewcommand" | "providecommand" | "DeclareMathOperator" | "def" | "gdef" | "edef" | "xdef" | "let" => {
                            // Le nom défini, avec ou sans accolades ; la suite est lue comme le reste.
                            self.spaces();
                            if self.c.get(self.i) == Some(&'*') {
                                self.i += 1;
                                self.spaces();
                            }
                            let boxed = self.c.get(self.i) == Some(&'{');
                            if boxed {
                                self.i += 1;
                                self.spaces();
                            }
                            if self.c.get(self.i) == Some(&'\\') {
                                self.i += 1;
                                let n = self.word();
                                self.defined.insert(n);
                            }
                            if boxed {
                                self.spaces();
                                if self.c.get(self.i) == Some(&'}') {
                                    self.i += 1;
                                }
                            }
                        }
                        "usepackage" | "RequirePackage" => {
                            for p in self.group().unwrap_or_default().split(',') {
                                self.defined.extend(k.packages.get(p.trim()).into_iter().flatten().map(|m| m.to_string()));
                            }
                        }
                        "begin" => match self.group() {
                            Some(e) if k.environments.contains(e.as_str()) => envs.push(e),
                            Some(e) => return Some(format!("unknown environment {e}")),
                            None => return Some("\\begin needs a name in braces".into()),
                        },
                        "end" => {
                            let e = self.group().unwrap_or_default();
                            if envs.pop().as_ref() != Some(&e) {
                                return Some(format!("\\end{{{e}}} does not match its \\begin"));
                            }
                        }
                        "left" => lefts += 1,
                        "right" => {
                            lefts -= 1;
                            if lefts < 0 {
                                return Some("\\right has no \\left".into());
                            }
                        }
                        n if self.defined.contains(n) || k.commands.contains(n) => {}
                        n => {
                            let from = k.packages.iter().find(|(_, m)| m.contains(&n)).map(|(p, _)| format!(" (it comes with \\usepackage{{{p}}}, to put in a formula before)")).unwrap_or_default();
                            return Some(format!("unknown command \\{n}{from}"));
                        }
                    }
                }
                _ => {}
            }
        }
        if let Some(e) = envs.pop() {
            Some(format!("\\begin{{{e}}} is never closed"))
        } else if braces > 0 {
            Some("an opening { is never closed".into())
        } else if lefts > 0 {
            Some("\\left has no \\right".into())
        } else {
            None
        }
    }
}

fn scan(formula: &str, defined: &mut HashSet<String>) -> Option<String> {
    Scan { c: formula.chars().collect(), i: 0, defined }.run()
}

/// Lignes hors des blocs de code qui ne deviendraient pas ce que leur auteur croit.
fn structure(md: &str, out: &mut Vec<String>) {
    let (mut fence, mut open, mut dollars): (Option<(char, usize, usize)>, Vec<usize>, Option<usize>) = (None, vec![], None);
    for (i, l) in md.lines().enumerate() {
        let (n, t) = (i + 1, l.trim());
        if let Some((c, len, _)) = fence {
            if t.len() >= len && t.chars().all(|x| x == c) {
                fence = None;
            }
            continue;
        }
        if let Some((c, len, _)) = is_fence(l) {
            fence = Some((c, len, n));
            continue;
        }
        if dollars.is_some() {
            if t.ends_with("$$") {
                dollars = None;
            }
            continue;
        }
        if let Some(rest) = t.strip_prefix("$$") {
            if rest.is_empty() || !rest.ends_with("$$") {
                dollars = Some(n);
            }
        } else if t == ":::" {
            if open.pop().is_none() {
                out.push(format!("line {n}: this ::: closes nothing"));
            }
        } else if let Some(kind) = t.strip_prefix(":::") {
            open.push(n);
            let word = kind.split_whitespace().next().unwrap_or("");
            if !["info", "success", "warning", "tip", "details", "details-open"].contains(&word) {
                out.push(format!("line {n}: unknown block :::{word}, shown as an information callout"));
            }
        } else if t.match_indices("](").any(|(i, _)| t[..i].rfind('[').is_some_and(|o| t[o..i].contains('$'))) {
            out.push(format!("line {n}: a formula in the text of a link is not part of the link, only the text around it is clickable: put it after the link"));
        } else if t.contains("![") && t.contains("](") {
            out.push(format!("line {n}: an image cannot be written in the text, see add_image_to_page"));
        } else if t.starts_with('<') && t[1..].trim_start_matches('/').starts_with(|c: char| c.is_ascii_alphabetic()) && t.contains('>') {
            out.push(format!("line {n}: HTML is shown as plain text"));
        }
    }
    if let Some((_, _, n)) = fence {
        out.push(format!("line {n}: this code block is never closed"));
    }
    if let Some(n) = dollars {
        out.push(format!("line {n}: this $$ is never closed"));
    }
    out.extend(open.into_iter().map(|n| format!("line {n}: this ::: block is never closed, everything after it is inside")));
}

/// Défauts d'un texte. `before` : texte qui le précède dans la page, `preamble` : macros LaTeX de l'espace.
pub fn problems(md: &str, before: &str, preamble: &str) -> Vec<String> {
    let mut out = vec![];
    structure(md, &mut out);
    let mut defined = HashSet::new();
    scan(preamble, &mut defined);
    let mut earlier = vec![];
    formulas(&parse_markdown(before), &mut earlier);
    for f in earlier {
        scan(&f, &mut defined);
    }
    let mut own = vec![];
    formulas(&parse_markdown(md), &mut own);
    for f in own {
        if let Some(why) = scan(&f, &mut defined) {
            let short: String = f.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(80).collect();
            out.push(format!("formula `{short}`: {why}"));
        }
    }
    out.truncate(MAX_PROBLEMS);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn why(formula: &str) -> Option<String> {
        problems(&format!("$$\n{formula}\n$$"), "", "").pop()
    }

    #[test]
    fn sound_formulas_pass() {
        for ok in [
            r"\int_0^1 x\,dx = \frac{1}{2}", r"\left\{ x \in \mathbb{R} \mid x > 0 \right\}", r"\begin{pmatrix} a & b \\ c & d \end{pmatrix}",
            r"\begin{aligned} x &= 1 \\ y &= \left( 2 \right) \end{aligned}", r"\operatorname*{argmax}_x f", r"50\,\% \text{ des cas}", r"\newcommand{\ien}[1]{[\![1,#1]\!]} \ien{n}",
            r"\DeclareMathOperator{\Ker}{Ker} \Ker f", r"\def\al{\alpha} \al", r"\let\eps\varepsilon \eps", r"\usepackage{physics} \dv{f}{x}", r"\usepackage{mhchem} \ce{H2O}", r"a % \oups",
            r"\underbrace{a+b}_{\text{somme}} \xrightarrow{f} \overline{z}", r"\cfrac{1}{1+\cfrac{1}{x}}",
        ] {
            assert_eq!(why(ok), None, "{ok}");
        }
    }

    #[test]
    fn faulty_formulas_say_why() {
        for (bad, part) in [
            (r"\foo x", "unknown command \\foo"), (r"\frac{1}{2", "never closed"), (r"a}", "no opening"), (r"\left( x", "no \\right"), (r"x \right)", "no \\left"),
            (r"\begin{pmatrix} a", "never closed"), (r"\begin{tabular}a\end{tabular}", "unknown environment"), (r"\begin{cases} a \end{pmatrix}", "does not match"), (r"a & b", "only allowed"),
            (r"\dv{f}{x}", "\\usepackage{physics}"), (r"\ce{H2O}", "\\usepackage{mhchem}"),
        ] {
            assert!(why(bad).is_some_and(|w| w.contains(part)), "{bad}: {:?}", why(bad));
        }
    }

    #[test]
    fn macros_come_from_the_workspace_the_page_or_an_earlier_formula() {
        assert_eq!(problems("$\\ien$ et $\\al$", "$\\def\\al{a}$", "\\newcommand{\\ien}{n}"), Vec::<String>::new());
        assert_eq!(problems("$\\newcommand{\\R}{\\mathbb R}$ puis\n\n- $\\zz$\n- $\\R$\n\n:::details $\\yy$\n| a |\n| --- |\n| $\\R$ |\n:::", "", "").len(), 2);
        // Utilisée avant d'être définie : une erreur dans la page aussi.
        assert_eq!(problems("$\\xx$ $\\def\\xx{a}$", "", "").len(), 1);
    }

    #[test]
    fn blocks_that_would_not_be_understood_are_named() {
        let p = problems(":::attention\nx\n:::\n\n![a](b.png)\n\n<details>\n\n```html\n<b>:::\n```\n\n:::info\ny", "", "");
        assert_eq!(p.len(), 4, "{p:?}");
        assert!(p[0].contains("line 1") && p[1].contains("line 5") && p[2].contains("line 7") && p[3].contains("line 13"), "{p:?}");
        assert!(problems("Si a < b et 5 $ ou 6 $ ;\n\n:::tip\nok\n:::", "", "").is_empty());
    }
}
