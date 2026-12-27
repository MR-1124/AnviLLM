use crate::markdown::{parse, Kind};

fn shown(source: &str) -> String {
    parse(source, false).into_iter().map(|block| block.text).collect::<Vec<_>>().join("\n")
}

#[test]
fn formulas_become_text() {
    for (source, expected) in [
        (r"$\binom{8}{3} = 56$", "(8 choose 3) = 56"),
        (r"$$56 \times 56 \times 6 = 18{,}816$$", "56 × 56 × 6 = 18,816"),
        (r"So \(56\times56=3136\) ways.", "So 56 × 56 = 3136 ways."),
        (r"\[ x = \frac{-b \pm \sqrt{b^2 - 4ac}}{2a} \]", "x = (-b ± √(b² - 4ac))/(2a)"),
        (r"$\frac{8!}{3! \cdot 5!}$", "8!/(3! · 5!)"),
        (r"$\frac{1}{2}$ and $\dfrac12$", "1/2 and 1/2"),
        (r"$x^{10} + y^n + 2^{k+1} + e^x$", "x¹⁰ + yⁿ + 2^(k+1) + e^x"),
        (r"$a_1 + a_{12} + a_n + v_{\text{max}}$", "a₁ + a₁₂ + a_n + v_max"),
        (r"$\sqrt{2} + \sqrt[3]{x+1}$", "√2 + ³√(x+1)"),
        (r"$\sum_{i=1}^{n} i = \frac{n(n+1)}{2}$", "∑(i = 1 to n) i = n(n+1)/2"),
        (r"$\lim_{x \to 0} \frac{\sin x}{x} = 1$", "lim(x → 0) (sin x)/x = 1"),
        (r"$A = \pi r^2$, $90^\circ$", "A = π r², 90°"),
        (r"$E = mc^2$ for the $n$th time", "E = mc² for the nth time"),
        (r"$$\frac{d}{dx}[x^3 \sin(x)] = 3x^2 \sin(x)$$", "d/dx[x³ sin(x)] = 3x² sin(x)"),
        (r"$2,000 at 5% = $0.05$ is $A = P \left(1 + \frac{r}{n}\right)^{nt}$", "$2,000 at 5% = 0.05 is A = P (1 + r/n)^(nt)"),
        (r"$S_{100} = \frac{100}{2}(1 + 100)$", "S₁₀₀ = (100/2)(1 + 100)"),
        (r"$2\frac{1}{2} \times \frac{1}{2} \sqrt{x}$", "2(1/2) × (1/2) √x"),
        (r"$\frac{P(B|A) \cdot P(A)}{P(B)}$", "(P(B|A) · P(A))/P(B)"),
        (r"$\left( a \cdot b \right)^2 \approx 50\%$", "(a · b)² ≈ 50%"),
    ] {
        assert_eq!(shown(source), expected, "{source}");
    }
}

#[test]
fn a_calculation_in_steps_keeps_its_lines() {
    let source = "It is:\n$$\n\\begin{aligned}\nx &= 2 + 3 \\\\\n  &= 5\n\\end{aligned}\n$$\nDone.";
    let blocks = parse(source, false);
    assert_eq!(blocks.len(), 3);
    assert_eq!(blocks[1].text, "x = 2 + 3\n= 5");
    assert_eq!(blocks[2].text, "Done.");
}

#[test]
fn money_shell_and_code_stay() {
    for text in [
        "It costs $5 or $10.", "From $5-$10, maybe $5/$6.", "Set $HOME and $PATH.",
        "$HOME/$USER and $a$b", "echo $x; echo $y", "US$5 and A$6", "$100", "a $ b $ c", "$foo_bar$", "$1,$2",
        "C:\\[dir]", "$my var$",
    ] {
        assert_eq!(shown(text), text);
    }
    assert_eq!(shown(r"\$5 and \$6"), "$5 and $6");
    assert_eq!(shown(r"`$\frac{1}{2}$`"), r"$\frac{1}{2}$");
    assert_eq!(shown("```sh\n$$x^2$$\n```"), "$$x^2$$");
    // Not simple, so better as it was written.
    for text in [r"$\begin{pmatrix} 1 & 2 \end{pmatrix}$", r"$\unknown{x}$", r"$\frac{1}{2$"] {
        assert_eq!(shown(text), text);
    }
}

/// No piece of LaTeX may show up for a moment, and what is there may only grow.
#[test]
fn nothing_flickers_while_it_is_written() {
    let source = "The answer:\n\n- $\\binom{8}{3} = 56$ rows, and \\(x^2\\) too\n\n$$\n56 \\times 56 = 3136\n$$\n\nSo $56 \\times 6$ it is.";
    let mut before = String::new();
    for (end, _) in source.char_indices().chain([(source.len(), ' ')]) {
        // The dash of a list is text until its space is there.
        if source[..end].trim_end().ends_with("\n-") {
            continue;
        }
        let blocks = parse(&source[..end], true);
        let text: String = blocks.iter().map(|block| block.text.trim_end()).collect::<Vec<_>>().join("|");
        assert!(!text.contains(['$', '\\', '{']), "{text}");
        assert!(text.starts_with(before.trim_end_matches('|')), "{before} -> {text}");
        before = text;
    }
    assert_eq!(before, "The answer:|(8 choose 3) = 56 rows, and x² too|56 × 56 = 3136|So 56 × 6 it is.");
    // A price only waits for the next word.
    assert_eq!(parse("It costs $5", true)[0].text, "It costs ");
    assert_eq!(parse("It costs $5 for", true)[0].text, "It costs $5 for");
    assert_eq!(parse("It costs $5\n\nNext", true)[0].text, "It costs $5");
    assert_eq!(parse("$HO", true)[0].text, "$HO");
    assert!(matches!(parse("- $5", false)[0].kind, Kind::Item(_)));
}
