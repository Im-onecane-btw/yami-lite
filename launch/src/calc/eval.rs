//! Expression evaluator: a Pratt parser that computes as it parses.
//!
//! Grammar, loosest first: `+ -` (with Spotlight percent: `200 + 10%` is 220), `* / mod`
//! and implicit multiplication (`2pi`, `2(3+4)`, `(1+2)(3+4)`), unary `-`, `^` (right
//! associative, binds tighter than unary minus: `-2^2` is -4), postfix `!`, `%`, `°`.

use std::f64::consts::{E, PI, TAU};

#[derive(Clone, Debug, PartialEq)]
enum Tok {
    Num(f64),
    Ident(String),
    Op(char),
    Comma,
    LParen,
    RParen,
}

#[derive(Clone, Debug)]
struct Token {
    tok: Tok,
    /// Byte offsets in the source, to tell `1,5` from `1, 5`.
    start: usize,
    end: usize,
}

/// What the expression used, so the provider can tell math from a plain word or number.
#[derive(Default, Debug)]
pub struct Used {
    pub operators: bool,
    pub functions: bool,
    pub digits: bool,
}

pub fn eval(src: &str) -> Result<(f64, Used), String> {
    let tokens = lex(src)?;
    let mut p = Parser {
        t: tokens,
        i: 0,
        used: Used::default(),
        arg_depth: 0,
        src,
    };
    let v = p.expr(0)?;
    if p.i < p.t.len() {
        return Err(format!("unexpected {:?}", p.t[p.i].tok));
    }
    Ok((v, p.used))
}

fn lex(src: &str) -> Result<Vec<Token>, String> {
    let b = src.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < src.len() {
        let c = src[i..].chars().next().unwrap();
        let start = i;
        let push = |out: &mut Vec<Token>, tok, end| out.push(Token { tok, start, end });
        match c {
            ' ' | '\t' => i += 1,
            '0' if matches!(b.get(i + 1), Some(b'x' | b'X' | b'b' | b'B' | b'o' | b'O')) => {
                let radix = match b[i + 1] {
                    b'x' | b'X' => 16,
                    b'b' | b'B' => 2,
                    _ => 8,
                };
                let mut j = i + 2;
                while j < b.len() && ((b[j] as char).is_digit(radix) || b[j] == b'_') {
                    j += 1;
                }
                let digits: String = src[i + 2..j].chars().filter(|c| *c != '_').collect();
                let v = u64::from_str_radix(&digits, radix)
                    .map_err(|_| format!("bad number {}", &src[i..j]))?;
                push(&mut out, Tok::Num(v as f64), j);
                i = j;
            }
            '0'..='9' | '.' => {
                let mut j = i;
                while j < b.len() && (b[j].is_ascii_digit() || b[j] == b'.' || b[j] == b'_') {
                    j += 1;
                }
                // Exponent: 1e3, 2.5E-4 (but `2e` alone is 2·e).
                if j < b.len() && (b[j] == b'e' || b[j] == b'E') {
                    let mut k = j + 1;
                    if k < b.len() && (b[k] == b'+' || b[k] == b'-') {
                        k += 1;
                    }
                    if k < b.len() && b[k].is_ascii_digit() {
                        while k < b.len() && b[k].is_ascii_digit() {
                            k += 1;
                        }
                        j = k;
                    }
                }
                let text: String = src[i..j].chars().filter(|c| *c != '_').collect();
                let v: f64 = text
                    .parse()
                    .map_err(|_| format!("bad number {}", &src[i..j]))?;
                push(&mut out, Tok::Num(v), j);
                i = j;
            }
            ',' | ';' => {
                push(&mut out, Tok::Comma, i + 1);
                i += 1;
            }
            '(' | '[' => {
                push(&mut out, Tok::LParen, i + 1);
                i += 1;
            }
            ')' | ']' => {
                push(&mut out, Tok::RParen, i + 1);
                i += 1;
            }
            '+' | '-' | '*' | '/' | '^' | '!' | '%' | '°' | '×' | '÷' | '−' | '·' => {
                let op = match c {
                    '×' | '·' => '*',
                    '÷' => '/',
                    '−' => '-',
                    o => o,
                };
                let end = i + c.len_utf8();
                // `**` is power too.
                if op == '*' && src[end..].starts_with('*') {
                    push(&mut out, Tok::Op('^'), end + 1);
                    i = end + 1;
                } else {
                    push(&mut out, Tok::Op(op), end);
                    i = end;
                }
            }
            c if c.is_alphabetic() || c == 'π' => {
                let mut j = i;
                for (k, ch) in src[i..].char_indices() {
                    if ch.is_alphanumeric() || ch == '_' || ch == 'π' {
                        j = i + k + ch.len_utf8();
                    } else {
                        break;
                    }
                }
                push(&mut out, Tok::Ident(src[i..j].to_lowercase()), j);
                i = j;
            }
            other => return Err(format!("unexpected {other:?}")),
        }
    }
    Ok(out)
}

struct Parser<'a> {
    t: Vec<Token>,
    i: usize,
    used: Used,
    /// Inside the argument list of a multi-argument function, where `,` separates.
    arg_depth: usize,
    #[allow(dead_code)]
    src: &'a str,
}

const MULTI_ARG: &[&str] = &[
    "min", "max", "pow", "atan2", "gcd", "lcm", "hypot", "root", "log",
];

impl Parser<'_> {
    fn peek(&self) -> Option<&Tok> {
        self.t.get(self.i).map(|t| &t.tok)
    }

    fn next(&mut self) -> Option<Tok> {
        let t = self.t.get(self.i).map(|t| t.tok.clone());
        self.i += 1;
        t
    }

    /// Binding powers: (left, right).
    fn infix(&self) -> Option<(char, u8, u8)> {
        match self.peek()? {
            Tok::Op('+') => Some(('+', 10, 11)),
            Tok::Op('-') => Some(('-', 10, 11)),
            Tok::Op('*') => Some(('*', 20, 21)),
            Tok::Op('/') => Some(('/', 20, 21)),
            Tok::Ident(s) if s == "mod" => Some(('m', 20, 21)),
            Tok::Op('^') => Some(('^', 41, 40)),
            // Implicit multiplication: a number, name or "(" right after an operand.
            Tok::Num(_) | Tok::LParen => Some(('i', 20, 21)),
            Tok::Ident(s) if s != "mod" && s != "x" => Some(('i', 20, 21)),
            _ => None,
        }
    }

    fn expr(&mut self, min_bp: u8) -> Result<f64, String> {
        let mut lhs = self.prefix()?;
        loop {
            lhs = self.postfix(lhs);
            let Some((op, lbp, rbp)) = self.infix() else {
                break;
            };
            if lbp < min_bp {
                break;
            }
            if op != 'i' {
                self.next();
                self.used.operators = true;
            }
            // Spotlight percent: in `a + b%` and `a - b%` the percent is of `a`.
            if (op == '+' || op == '-') && self.percent_operand() {
                let Some(Tok::Num(b)) = self.next() else {
                    unreachable!("checked by percent_operand")
                };
                self.next(); // %
                let part = lhs * b / 100.0;
                lhs = if op == '+' { lhs + part } else { lhs - part };
                continue;
            }
            let rhs = self.expr(rbp)?;
            lhs = match op {
                '+' => lhs + rhs,
                '-' => lhs - rhs,
                '*' | 'i' => lhs * rhs,
                '/' => {
                    if rhs == 0.0 {
                        return Err("division by zero".into());
                    }
                    lhs / rhs
                }
                'm' => lhs.rem_euclid(rhs),
                '^' => lhs.powf(rhs),
                _ => unreachable!(),
            };
        }
        Ok(lhs)
    }

    /// The next operand is a plain number followed by `%` that ends this sum term.
    fn percent_operand(&self) -> bool {
        matches!(self.t.get(self.i).map(|t| &t.tok), Some(Tok::Num(_)))
            && matches!(self.t.get(self.i + 1).map(|t| &t.tok), Some(Tok::Op('%')))
            && !matches!(
                self.t.get(self.i + 2).map(|t| &t.tok),
                Some(Tok::Op('*' | '/' | '^')) | Some(Tok::Num(_)) | Some(Tok::LParen)
            )
    }

    fn postfix(&mut self, mut v: f64) -> f64 {
        loop {
            match self.peek() {
                Some(Tok::Op('!')) => {
                    self.next();
                    self.used.operators = true;
                    v = factorial(v);
                }
                Some(Tok::Op('%')) => {
                    self.next();
                    self.used.operators = true;
                    v /= 100.0;
                }
                Some(Tok::Op('°')) => {
                    self.next();
                    v = v.to_radians();
                }
                _ => return v,
            }
        }
    }

    fn prefix(&mut self) -> Result<f64, String> {
        let start = self.i;
        match self.next() {
            Some(Tok::Num(v)) => {
                self.used.digits = true;
                Ok(self.decimal_comma(start, v))
            }
            Some(Tok::Op('-')) => {
                self.used.operators = true;
                // Unary minus binds looser than ^ (so -2^2 = -4) but tighter than * /.
                Ok(-self.expr(30)?)
            }
            Some(Tok::Op('+')) => self.expr(30),
            Some(Tok::LParen) => {
                let saved = self.arg_depth;
                self.arg_depth = 0;
                let v = self.expr(0)?;
                self.arg_depth = saved;
                match self.next() {
                    Some(Tok::RParen) | None => Ok(v),
                    other => Err(format!("expected ), got {other:?}")),
                }
            }
            Some(Tok::Ident(name)) => self.ident(&name),
            Some(t) => Err(format!("unexpected {t:?}")),
            None => Err("unexpected end".into()),
        }
    }

    /// `2,5` written without spaces is 2.5 (Russian decimal comma), except where commas
    /// separate arguments: `min(1,2)`.
    fn decimal_comma(&mut self, start: usize, v: f64) -> f64 {
        if self.arg_depth > 0 || v.fract() != 0.0 {
            return v;
        }
        let (Some(num), Some(comma), Some(frac)) = (
            self.t.get(start),
            self.t.get(self.i),
            self.t.get(self.i + 1),
        ) else {
            return v;
        };
        if comma.tok != Tok::Comma || comma.start != num.end || frac.start != comma.end {
            return v;
        }
        let Tok::Num(_) = frac.tok else { return v };
        let digits = &self.src[frac.start..frac.end];
        if !digits.bytes().all(|b| b.is_ascii_digit()) {
            return v;
        }
        self.i += 2;
        format!("{}.{}", v, digits).parse().unwrap_or(v)
    }

    fn ident(&mut self, name: &str) -> Result<f64, String> {
        match name {
            "pi" | "π" | "пи" => return Ok(PI),
            "e" => return Ok(E),
            "tau" | "τ" => return Ok(TAU),
            "inf" | "infinity" => return Ok(f64::INFINITY),
            _ => {}
        }
        let f: fn(&[f64]) -> Option<f64> = match name {
            "sqrt" | "корень" => |a| Some(a[0].sqrt()),
            "cbrt" => |a| Some(a[0].cbrt()),
            "abs" => |a| Some(a[0].abs()),
            "exp" => |a| Some(a[0].exp()),
            "ln" => |a| Some(a[0].ln()),
            "log" | "lg" | "log10" => |a| {
                Some(if a.len() == 2 {
                    a[1].log(a[0])
                } else {
                    a[0].log10()
                })
            },
            "log2" => |a| Some(a[0].log2()),
            "sin" => |a| Some(a[0].sin()),
            "cos" => |a| Some(a[0].cos()),
            "tan" | "tg" => |a| Some(a[0].tan()),
            "cot" | "ctg" => |a| Some(1.0 / a[0].tan()),
            "asin" | "arcsin" => |a| Some(a[0].asin()),
            "acos" | "arccos" => |a| Some(a[0].acos()),
            "atan" | "arctan" | "arctg" => |a| Some(a[0].atan()),
            "sinh" | "sh" => |a| Some(a[0].sinh()),
            "cosh" | "ch" => |a| Some(a[0].cosh()),
            "tanh" | "th" => |a| Some(a[0].tanh()),
            "floor" => |a| Some(a[0].floor()),
            "ceil" => |a| Some(a[0].ceil()),
            "round" => |a| Some(a[0].round()),
            "trunc" => |a| Some(a[0].trunc()),
            "sign" | "sgn" => |a| Some(a[0].signum()),
            "deg" => |a| Some(a[0].to_degrees()),
            "rad" => |a| Some(a[0].to_radians()),
            "min" => |a| a.iter().copied().reduce(f64::min),
            "max" => |a| a.iter().copied().reduce(f64::max),
            "pow" => |a| (a.len() == 2).then(|| a[0].powf(a[1])),
            "root" => |a| (a.len() == 2).then(|| a[0].powf(1.0 / a[1])),
            "hypot" => |a| (a.len() == 2).then(|| a[0].hypot(a[1])),
            "atan2" => |a| (a.len() == 2).then(|| a[0].atan2(a[1])),
            "gcd" => |a| (a.len() == 2).then(|| gcd(a[0], a[1])),
            "lcm" => |a| (a.len() == 2).then(|| (a[0] * a[1]).abs() / gcd(a[0], a[1])),
            _ => return Err(format!("unknown name {name:?}")),
        };
        self.used.functions = true;
        let args = if self.peek() == Some(&Tok::LParen) {
            self.next();
            let multi = MULTI_ARG.contains(&name);
            let saved = self.arg_depth;
            self.arg_depth = usize::from(multi);
            let mut args = vec![self.expr(0)?];
            while multi && self.peek() == Some(&Tok::Comma) {
                self.next();
                args.push(self.expr(0)?);
            }
            self.arg_depth = saved;
            match self.next() {
                Some(Tok::RParen) | None => {}
                other => {
                    return Err(format!(
                        "expected ) after the arguments of {name}, got {other:?}"
                    ));
                }
            }
            args
        } else {
            // `sin 30°`, `sqrt 2`: one operand, binding like unary minus.
            vec![self.expr(30)?]
        };
        f(&args).ok_or_else(|| format!("wrong number of arguments for {name}"))
    }
}

fn factorial(v: f64) -> f64 {
    if v < 0.0 || v.fract() != 0.0 {
        return f64::NAN;
    }
    if v > 170.0 {
        return f64::INFINITY;
    }
    (1..=v as u64).fold(1.0, |acc, k| acc * k as f64)
}

fn gcd(a: f64, b: f64) -> f64 {
    let (mut a, mut b) = (a.abs().round() as u64, b.abs().round() as u64);
    while b != 0 {
        (a, b) = (b, a % b);
    }
    a as f64
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(s: &str) -> f64 {
        eval(s).unwrap_or_else(|e| panic!("{s}: {e}")).0
    }

    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-9 * b.abs().max(1.0)
    }

    #[test]
    fn precedence_and_associativity() {
        assert_eq!(v("1+2*3"), 7.0);
        assert_eq!(v("(1+2)*3"), 9.0);
        assert_eq!(v("2^3^2"), 512.0);
        assert_eq!(v("-2^2"), -4.0);
        assert_eq!(v("(-2)^2"), 4.0);
        assert_eq!(v("2*-3"), -6.0);
        assert_eq!(v("10/4"), 2.5);
        assert_eq!(v("7 mod 3"), 1.0);
        assert_eq!(v("-7 mod 3"), 2.0);
        assert_eq!(v("2**10"), 1024.0);
        assert_eq!(v("3 × 4 ÷ 2 − 1"), 5.0);
    }

    #[test]
    fn implicit_multiplication() {
        assert!(close(v("2pi"), 2.0 * PI));
        assert_eq!(v("2(3+4)"), 14.0);
        assert_eq!(v("(1+2)(3+4)"), 21.0);
        assert!(close(v("3sqrt(4)"), 6.0));
        assert_eq!(v("2^2 3"), 12.0);
    }

    #[test]
    fn functions_and_constants() {
        assert!(close(
            v("sqrt(2)*(3+sin(pi/4))"),
            2f64.sqrt() * (3.0 + (PI / 4.0).sin())
        ));
        assert!(close(v("sin(30°)"), 0.5));
        assert!(close(v("sin 30°"), 0.5));
        assert!(close(v("cos(pi)"), -1.0));
        assert!(close(v("ln(e)"), 1.0));
        assert_eq!(v("log(1000)"), 3.0);
        assert!(close(v("log(2, 8)"), 3.0));
        assert_eq!(v("min(3, 1, 2)"), 1.0);
        assert_eq!(v("max(1,2)"), 2.0);
        assert_eq!(v("gcd(12, 18)"), 6.0);
        assert_eq!(v("lcm(4,6)"), 12.0);
        assert_eq!(v("abs(-3)"), 3.0);
        assert_eq!(v("корень(16)"), 4.0);
        assert!(close(v("tg(пи/4)"), 1.0));
    }

    #[test]
    fn numbers() {
        assert_eq!(v("0xff + 0b101"), 260.0);
        assert_eq!(v("1_000_000 / 1e3"), 1000.0);
        assert_eq!(v("2.5e-1 * 4"), 1.0);
        assert!(close(v("2e"), 2.0 * E));
        assert_eq!(v(".5*2"), 1.0);
    }

    #[test]
    fn decimal_comma() {
        assert_eq!(v("2,5*4"), 10.0);
        assert_eq!(v("0,1+0,2"), 0.30000000000000004);
        assert_eq!(
            v("max(1,5)"),
            5.0,
            "a separator inside multi-argument functions"
        );
        assert_eq!(
            v("sqrt(6,25)"),
            2.5,
            "single-argument functions keep the decimal comma"
        );
    }

    #[test]
    fn percent_and_factorial() {
        assert_eq!(v("200+10%"), 220.0);
        assert_eq!(v("200-25%"), 150.0);
        assert_eq!(v("200*15%"), 30.0);
        assert_eq!(v("50%"), 0.5);
        assert_eq!(v("5!"), 120.0);
        assert_eq!(v("3!+1"), 7.0);
        assert!(v("171!").is_infinite());
    }

    #[test]
    fn errors() {
        assert!(eval("1/0").is_err());
        assert!(eval("2+").is_err());
        assert!(eval("foo(2)").is_err());
        assert!(eval("2 $ 3").is_err());
        assert!(eval("pow(2)").is_err());
        assert_eq!(
            v("(1+2"),
            3.0,
            "a missing closing paren is forgiven while typing"
        );
    }

    #[test]
    fn usage_flags() {
        let u = |s| eval(s).unwrap().1;
        assert!(!u("42").operators);
        assert!(u("2+2").operators);
        assert!(u("sqrt 2").functions);
        assert!(!u("pi").digits);
    }
}
