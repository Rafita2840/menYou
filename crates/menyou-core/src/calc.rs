//! The launcher's calculator (Phase 4): a small expression evaluator.
//!
//! Typing `=` first turns the launcher into a calculator; plain search also shows a
//! result when the text is clearly maths ([`looks_like_maths`]).
//!
//! Numbers take `.` as the decimal point and may use `_` or spaces between digit
//! groups. Operators: `+ - * / ^` (also `×`, `÷`, `x` between numbers and `**`),
//! `mod`, a trailing `%` for percent (`50%` is 0.5, `200 * 15%` is 30), and
//! brackets. Functions: `sqrt abs round floor ceil ln log sin cos tan asin acos atan`
//! (angles in radians, `deg` turns degrees into radians). Constants: `pi`, `e`.

/// Why an expression has no value.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CalcError {
    /// Not finished yet, such as `2 +` or `(3`.
    Incomplete,
    /// Something that is not maths.
    Invalid(String),
    /// Division by zero, or a result that is not a finite number.
    NotANumber,
}

impl std::fmt::Display for CalcError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Incomplete => f.write_str("Keep typing\u{2026}"),
            Self::Invalid(what) => write!(f, "Not maths: {what}"),
            Self::NotANumber => f.write_str("No number (division by zero?)"),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
enum Token {
    Num(f64),
    Name(String),
    Op(char),
    Open,
    Close,
}

fn tokens(text: &str) -> Result<Vec<Token>, CalcError> {
    let chars: Vec<char> = text.chars().collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c.is_whitespace() {
            i += 1;
        } else if c.is_ascii_digit() || c == '.' {
            let mut digits = String::new();
            // Digits since the last space between groups.
            let mut group = 0;
            while i < chars.len() {
                let d = chars[i];
                if d.is_ascii_digit() || d == '.' {
                    digits.push(d);
                    group += 1;
                } else if d == '_' {
                    // "1_000": ignored.
                } else if d == ' '
                    && (1..=3).contains(&group)
                    && !digits.contains('.')
                    && next_group_is_three(&chars, i + 1)
                {
                    // "1 000 000": a space between groups of three digits.
                    group = 0;
                } else if (d == 'e' || d == 'E')
                    && (chars.get(i + 1).is_some_and(char::is_ascii_digit)
                        || (matches!(chars.get(i + 1), Some('+' | '-'))
                            && chars.get(i + 2).is_some_and(char::is_ascii_digit)))
                {
                    digits.push('e');
                    if matches!(chars[i + 1], '+' | '-') {
                        i += 1;
                        digits.push(chars[i]);
                    }
                } else {
                    break;
                }
                i += 1;
            }
            let value = digits
                .parse::<f64>()
                .map_err(|_| CalcError::Invalid(digits.clone()))?;
            out.push(Token::Num(value));
        } else if c.is_alphabetic() {
            let mut name = String::new();
            while i < chars.len() && chars[i].is_alphanumeric() {
                name.push(chars[i].to_ascii_lowercase());
                i += 1;
            }
            // `x` between two numbers multiplies: "3 x 4".
            if name == "x" && matches!(out.last(), Some(Token::Num(_) | Token::Close)) {
                out.push(Token::Op('*'));
            } else {
                out.push(Token::Name(name));
            }
        } else {
            let token = match c {
                '+' | '-' | '/' | '^' | '%' => Token::Op(c),
                '−' => Token::Op('-'),
                '*' if chars.get(i + 1) == Some(&'*') => {
                    i += 1;
                    Token::Op('^')
                }
                '*' | '×' | '·' => Token::Op('*'),
                '÷' => Token::Op('/'),
                '(' => Token::Open,
                ')' => Token::Close,
                ',' => return Err(CalcError::Invalid(",".into())),
                other => return Err(CalcError::Invalid(other.to_string())),
            };
            out.push(token);
            i += 1;
        }
    }
    Ok(out)
}

fn next_group_is_three(chars: &[char], start: usize) -> bool {
    let run = chars[start..]
        .iter()
        .take_while(|c| c.is_ascii_digit())
        .count();
    run == 3 && chars.get(start + 3) != Some(&'.')
}

struct Parser {
    tokens: Vec<Token>,
    at: usize,
}

impl Parser {
    fn peek(&self) -> Option<&Token> {
        self.tokens.get(self.at)
    }

    fn next(&mut self) -> Option<Token> {
        let t = self.tokens.get(self.at).cloned();
        self.at += 1;
        t
    }

    /// sum := product (('+' | '-') product)*
    fn sum(&mut self) -> Result<f64, CalcError> {
        let mut value = self.product()?;
        while let Some(Token::Op(op @ ('+' | '-'))) = self.peek().cloned() {
            self.at += 1;
            // "200 + 15%" adds 15% of 200, as calculators do.
            let (rhs, percent) = self.product_with_percent()?;
            let rhs = if percent { value * rhs } else { rhs };
            value = if op == '+' { value + rhs } else { value - rhs };
        }
        Ok(value)
    }

    fn product_with_percent(&mut self) -> Result<(f64, bool), CalcError> {
        let start = self.at;
        let value = self.product()?;
        let percent = self.at == start + 2
            && matches!(self.tokens.get(start + 1), Some(Token::Op('%')))
            && matches!(self.tokens.get(start), Some(Token::Num(_)));
        Ok((value, percent))
    }

    /// product := power (('*' | '/' | 'mod' | implied) power)*
    fn product(&mut self) -> Result<f64, CalcError> {
        let mut value = self.power()?;
        loop {
            match self.peek() {
                Some(Token::Op(op @ ('*' | '/'))) => {
                    let op = *op;
                    self.at += 1;
                    let rhs = self.power()?;
                    value = if op == '*' { value * rhs } else { value / rhs };
                }
                Some(Token::Name(n)) if n == "mod" => {
                    self.at += 1;
                    let rhs = self.power()?;
                    value = value.rem_euclid(rhs);
                }
                // "2pi", "3(4+1)", "2 sqrt 9".
                Some(Token::Open | Token::Name(_)) => {
                    let rhs = self.power()?;
                    value *= rhs;
                }
                _ => return Ok(value),
            }
        }
    }

    /// power := unary ('^' power)?   (right to left: 2^3^2 is 2^9)
    fn power(&mut self) -> Result<f64, CalcError> {
        let base = self.unary()?;
        if let Some(Token::Op('^')) = self.peek() {
            self.at += 1;
            let exponent = self.power()?;
            return Ok(base.powf(exponent));
        }
        Ok(base)
    }

    /// unary := ('-' | '+') unary | postfix
    fn unary(&mut self) -> Result<f64, CalcError> {
        match self.peek() {
            Some(Token::Op('-')) => {
                self.at += 1;
                // -2^2 is -4, as in maths.
                Ok(-self.power()?)
            }
            Some(Token::Op('+')) => {
                self.at += 1;
                self.power()
            }
            _ => self.postfix(),
        }
    }

    /// postfix := atom '%'*
    fn postfix(&mut self) -> Result<f64, CalcError> {
        let mut value = self.atom()?;
        while let Some(Token::Op('%')) = self.peek() {
            self.at += 1;
            value /= 100.0;
        }
        Ok(value)
    }

    fn atom(&mut self) -> Result<f64, CalcError> {
        match self.next() {
            None => Err(CalcError::Incomplete),
            Some(Token::Num(n)) => Ok(n),
            Some(Token::Open) => {
                let value = self.sum()?;
                match self.next() {
                    Some(Token::Close) => Ok(value),
                    None => Err(CalcError::Incomplete),
                    Some(_) => Err(CalcError::Invalid("unclosed bracket".into())),
                }
            }
            Some(Token::Name(name)) => match name.as_str() {
                "pi" | "π" => Ok(std::f64::consts::PI),
                "e" => Ok(std::f64::consts::E),
                "tau" => Ok(std::f64::consts::TAU),
                _ => {
                    let f = function(&name).ok_or_else(|| CalcError::Invalid(name.clone()))?;
                    let arg = self.power()?;
                    Ok(f(arg))
                }
            },
            Some(Token::Close) => Err(CalcError::Invalid(")".into())),
            Some(Token::Op(op)) => Err(CalcError::Invalid(op.to_string())),
        }
    }
}

fn function(name: &str) -> Option<fn(f64) -> f64> {
    Some(match name {
        "sqrt" => f64::sqrt,
        "abs" => f64::abs,
        "round" => f64::round,
        "floor" => f64::floor,
        "ceil" => f64::ceil,
        "ln" => f64::ln,
        "log" => f64::log10,
        "sin" => f64::sin,
        "cos" => f64::cos,
        "tan" => f64::tan,
        "asin" => f64::asin,
        "acos" => f64::acos,
        "atan" => f64::atan,
        "deg" => f64::to_radians,
        _ => return None,
    })
}

/// Evaluates `text`.
pub fn eval(text: &str) -> Result<f64, CalcError> {
    let tokens = tokens(text)?;
    if tokens.is_empty() {
        return Err(CalcError::Incomplete);
    }
    let mut parser = Parser { tokens, at: 0 };
    let value = parser.sum()?;
    if let Some(t) = parser.peek() {
        return Err(match t {
            Token::Close => CalcError::Invalid(")".into()),
            _ => CalcError::Invalid("extra text".into()),
        });
    }
    if value.is_finite() {
        Ok(value)
    } else {
        Err(CalcError::NotANumber)
    }
}

/// A result as the launcher shows and copies it: up to 12 significant digits, no
/// trailing zeros, scientific notation when very large or small.
pub fn format(value: f64) -> String {
    if value == 0.0 {
        return "0".into();
    }
    let magnitude = value.abs();
    if !(1e-6..1e15).contains(&magnitude) {
        let text = format!("{value:.11e}");
        let (mantissa, exponent) = text.split_once('e').unwrap_or((&text, "0"));
        let mantissa = trim_zeros(mantissa);
        return format!("{mantissa}e{exponent}");
    }
    let digits = 12 - (magnitude.log10().floor() as i32 + 1);
    let decimals = digits.clamp(0, 12) as usize;
    let text = format!("{value:.decimals$}");
    let text = trim_zeros(&text);
    if text == "-0" { "0".into() } else { text }
}

fn trim_zeros(text: &str) -> String {
    if text.contains('.') {
        text.trim_end_matches('0').trim_end_matches('.').to_owned()
    } else {
        text.to_owned()
    }
}

/// Whether plain search text is clearly maths, so the launcher shows its value
/// without `=`: it has a digit and an operator or function, and evaluates. A lone
/// number, or text like "7-zip" or "office 365", is not.
pub fn looks_like_maths(text: &str) -> bool {
    let text = text.trim();
    if !text.chars().any(|c| c.is_ascii_digit()) {
        return false;
    }
    let Ok(tokens) = tokens(text) else {
        return false;
    };
    let has_op = tokens.iter().any(|t| {
        matches!(t, Token::Op(_) | Token::Open)
            || matches!(t, Token::Name(n) if function(n).is_some() || n == "mod")
    });
    let names_ok = tokens.iter().all(|t| match t {
        Token::Name(n) => matches!(n.as_str(), "pi" | "e" | "tau" | "mod") || function(n).is_some(),
        _ => true,
    });
    // "7-zip" has a name that is not maths; "-5" alone is a number.
    let lone_number = matches!(
        tokens.as_slice(),
        [Token::Num(_)] | [Token::Op('-' | '+'), Token::Num(_)]
    );
    has_op && names_ok && !lone_number && eval(text).is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(text: &str) -> f64 {
        eval(text).unwrap_or_else(|e| panic!("{text}: {e}"))
    }

    #[test]
    fn arithmetic() {
        assert_eq!(v("1 + 2 * 3"), 7.0);
        assert_eq!(v("(1 + 2) * 3"), 9.0);
        assert_eq!(v("2^3^2"), 512.0);
        assert_eq!(v("2**10"), 1024.0);
        assert_eq!(v("-2^2"), -4.0);
        assert_eq!(v("10 / 4"), 2.5);
        assert_eq!(v("7 mod 3"), 1.0);
        assert_eq!(v("3 x 4"), 12.0);
        assert_eq!(v("6 ÷ 3 × 2"), 4.0);
        assert_eq!(v("2(3+4)"), 14.0);
        assert_eq!(v("1_000 + 1"), 1001.0);
        assert_eq!(v("1 000 000 / 1000"), 1000.0);
        assert_eq!(v("1.5e3"), 1500.0);
    }

    #[test]
    fn percent() {
        assert_eq!(v("50%"), 0.5);
        assert_eq!(v("200 * 15%"), 30.0);
        assert_eq!(v("200 + 10%"), 220.0);
        assert_eq!(v("200 - 10%"), 180.0);
    }

    #[test]
    fn functions_and_constants() {
        assert_eq!(v("sqrt 16"), 4.0);
        assert_eq!(v("sqrt(16) + 1"), 5.0);
        assert!((v("2pi") - std::f64::consts::TAU).abs() < 1e-12);
        assert!((v("sin(deg 90)") - 1.0).abs() < 1e-12);
        assert_eq!(v("log 1000"), 3.0);
        assert_eq!(v("abs(-3)"), 3.0);
    }

    #[test]
    fn errors() {
        assert_eq!(eval("2 +"), Err(CalcError::Incomplete));
        assert_eq!(eval("(3"), Err(CalcError::Incomplete));
        assert_eq!(eval(""), Err(CalcError::Incomplete));
        assert_eq!(eval("1/0"), Err(CalcError::NotANumber));
        assert!(matches!(eval("2 + foo"), Err(CalcError::Invalid(_))));
        assert!(matches!(eval("3)"), Err(CalcError::Invalid(_))));
        assert!(matches!(eval("1,5"), Err(CalcError::Invalid(_))));
    }

    #[test]
    fn formatting() {
        assert_eq!(format(7.0), "7");
        assert_eq!(format(0.1 + 0.2), "0.3");
        assert_eq!(format(1.0 / 3.0), "0.333333333333");
        assert_eq!(format(-2.5), "-2.5");
        assert_eq!(format(1e20), "1e20");
        assert_eq!(format(123456789.0), "123456789");
        assert_eq!(format(0.0), "0");
    }

    #[test]
    fn what_counts_as_maths() {
        assert!(looks_like_maths("2+2"));
        assert!(looks_like_maths("12 * 7"));
        assert!(looks_like_maths("sqrt 2"));
        assert!(looks_like_maths("(4)"));
        assert!(!looks_like_maths("7-zip"));
        assert!(!looks_like_maths("office 365"));
        assert!(!looks_like_maths("42"));
        assert!(!looks_like_maths("-5"));
        assert!(!looks_like_maths("firefox"));
        assert!(!looks_like_maths("2 +"));
    }
}
