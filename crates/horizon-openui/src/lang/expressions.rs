//! The Pratt expression parser (lang-core `parser/expressions.ts`).

use std::rc::Rc;

use super::ast::Ast;
use super::builtins::is_builtin;
use super::lexer::{Tok, Token};

const PREC_TERNARY: u8 = 1;
const PREC_OR: u8 = 2;
const PREC_AND: u8 = 3;
const PREC_EQ: u8 = 4;
const PREC_CMP: u8 = 5;
const PREC_ADD: u8 = 6;
const PREC_MUL: u8 = 7;
const PREC_UNARY: u8 = 8;
const PREC_MEMBER: u8 = 9;

/// One statement's tokens as an expression.
pub fn parse_expression(tokens: &[Token]) -> Ast {
    let mut p = Parser { tokens, pos: 0 };
    p.expr(0)
}

struct Parser<'a> {
    tokens: &'a [Token],
    pos: usize,
}

const EOF: Tok = Tok::Eof;

impl Parser<'_> {
    fn cur(&self) -> &Tok {
        self.tokens.get(self.pos).map_or(&EOF, |t| &t.t)
    }

    fn peek(&self, ahead: usize) -> Option<&Tok> {
        self.tokens.get(self.pos + ahead).map(|t| &t.t)
    }

    fn adv(&mut self) -> Tok {
        let t = self.cur().clone();
        self.pos += 1;
        t
    }

    fn eat(&mut self, kind: &Tok) {
        if self.cur() == kind {
            self.pos += 1;
        }
    }

    fn infix_prec(t: &Tok) -> u8 {
        match t {
            Tok::Question => PREC_TERNARY,
            Tok::Or => PREC_OR,
            Tok::And => PREC_AND,
            Tok::EqEq | Tok::NotEq => PREC_EQ,
            Tok::Greater | Tok::Less | Tok::GreaterEq | Tok::LessEq => PREC_CMP,
            Tok::Plus | Tok::Minus => PREC_ADD,
            Tok::Star | Tok::Slash | Tok::Percent => PREC_MUL,
            Tok::Dot | Tok::LBrack => PREC_MEMBER,
            _ => 0,
        }
    }

    fn expr(&mut self, min: u8) -> Ast {
        let mut left = self.prefix();
        while Self::infix_prec(self.cur()) > min {
            left = self.infix(left);
        }
        left
    }

    fn prefix(&mut self) -> Ast {
        match self.cur().clone() {
            Tok::Str(s) => {
                self.adv();
                Ast::Str(s)
            }
            Tok::Num(n) => {
                self.adv();
                Ast::Num(n)
            }
            Tok::True => {
                self.adv();
                Ast::Bool(true)
            }
            Tok::False => {
                self.adv();
                Ast::Bool(false)
            }
            Tok::Null => {
                self.adv();
                Ast::Null
            }
            Tok::LBrack => self.arr(),
            Tok::LBrace => self.obj(),
            Tok::StateVar(name) => {
                self.adv();
                if *self.cur() == Tok::Equals {
                    self.adv();
                    let value = self.expr(0);
                    return Ast::Assign { target: name, value: Rc::new(value) };
                }
                Ast::StateRef(name)
            }
            Tok::Type(name) => {
                // Built-ins need their `@`; only `Action` is written without one.
                if self.peek(1) == Some(&Tok::LParen) && (!is_builtin(&name) || name == "Action") {
                    return self.comp();
                }
                self.adv();
                Ast::Ref(name)
            }
            Tok::BuiltinCall(name) => {
                if self.peek(1) == Some(&Tok::LParen) {
                    let mut call = self.comp();
                    if let Ast::Comp { name, func, .. } = &mut call
                        && !is_builtin(name)
                    {
                        *func = true;
                    }
                    return call;
                }
                self.adv();
                Ast::Ref(name)
            }
            Tok::Ident(name) => {
                self.adv();
                Ast::Ref(name)
            }
            Tok::Not => {
                self.adv();
                Ast::Unary { op: "!", operand: Rc::new(self.expr(PREC_UNARY)) }
            }
            Tok::Minus => {
                self.adv();
                Ast::Unary { op: "-", operand: Rc::new(self.expr(PREC_UNARY)) }
            }
            Tok::LParen => {
                self.adv();
                let inner = self.expr(0);
                self.eat(&Tok::RParen);
                inner
            }
            _ => {
                self.adv();
                Ast::Null
            }
        }
    }

    fn infix(&mut self, left: Ast) -> Ast {
        let bin = |op: &'static str, prec: u8, p: &mut Self, left: Ast| {
            p.adv();
            let right = p.expr(prec);
            Ast::BinOp { op, left: Rc::new(left), right: Rc::new(right) }
        };
        match self.cur() {
            Tok::Plus => bin("+", PREC_ADD, self, left),
            Tok::Minus => bin("-", PREC_ADD, self, left),
            Tok::Star => bin("*", PREC_MUL, self, left),
            Tok::Slash => bin("/", PREC_MUL, self, left),
            Tok::Percent => bin("%", PREC_MUL, self, left),
            Tok::EqEq => bin("==", PREC_EQ, self, left),
            Tok::NotEq => bin("!=", PREC_EQ, self, left),
            Tok::Greater => bin(">", PREC_CMP, self, left),
            Tok::Less => bin("<", PREC_CMP, self, left),
            Tok::GreaterEq => bin(">=", PREC_CMP, self, left),
            Tok::LessEq => bin("<=", PREC_CMP, self, left),
            Tok::And => bin("&&", PREC_AND, self, left),
            Tok::Or => bin("||", PREC_OR, self, left),
            Tok::Question => {
                self.adv();
                let then = self.expr(0);
                self.eat(&Tok::Colon);
                let els = self.expr(0);
                Ast::Ternary { cond: Rc::new(left), then: Rc::new(then), els: Rc::new(els) }
            }
            Tok::Dot => {
                self.adv();
                let field = match self.adv() {
                    Tok::Ident(s) | Tok::Type(s) => s,
                    Tok::Str(s) => s.to_string(),
                    Tok::Num(n) => super::value::js_number_string(n),
                    Tok::StateVar(s) => s.trim_start_matches('$').to_owned(),
                    _ => "?".to_owned(),
                };
                Ast::Member { obj: Rc::new(left), field }
            }
            Tok::LBrack => {
                self.adv();
                let index = self.expr(0);
                self.eat(&Tok::RBrack);
                Ast::Index { obj: Rc::new(left), index: Rc::new(index) }
            }
            _ => left,
        }
    }

    fn comp(&mut self) -> Ast {
        let name = match self.adv() {
            Tok::Type(s) | Tok::BuiltinCall(s) => s,
            _ => String::new(),
        };
        self.eat(&Tok::LParen);
        let mut args = Vec::new();
        while !matches!(self.cur(), Tok::RParen | Tok::Eof) {
            args.push(Rc::new(self.expr(0)));
            if *self.cur() == Tok::Comma {
                self.adv();
            }
        }
        self.eat(&Tok::RParen);
        Ast::comp(name, args)
    }

    fn arr(&mut self) -> Ast {
        self.adv();
        let mut els = Vec::new();
        while !matches!(self.cur(), Tok::RBrack | Tok::Eof) {
            els.push(Rc::new(self.expr(0)));
            if *self.cur() == Tok::Comma {
                self.adv();
            }
        }
        self.eat(&Tok::RBrack);
        Ast::Arr(els)
    }

    fn obj(&mut self) -> Ast {
        self.adv();
        let mut entries = Vec::new();
        while !matches!(self.cur(), Tok::RBrace | Tok::Eof) {
            let key = match self.adv() {
                Tok::Ident(s) | Tok::Type(s) => s,
                Tok::Str(s) => s.to_string(),
                Tok::Num(n) => super::value::js_number_string(n),
                Tok::StateVar(s) => s.trim_start_matches('$').to_owned(),
                _ => "?".to_owned(),
            };
            self.eat(&Tok::Colon);
            entries.push((key, Rc::new(self.expr(0))));
            if *self.cur() == Tok::Comma {
                self.adv();
            }
        }
        self.eat(&Tok::RBrace);
        Ast::Obj(entries)
    }
}
