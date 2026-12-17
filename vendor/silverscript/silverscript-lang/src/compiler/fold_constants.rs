//! KPF: integer arithmetic of constants done once, at compile time.
//!
//! `a op b` where both sides are integer literals, constants of the contract
//! or such arithmetic, and `op` is `+ - * / %`, becomes the literal the VM
//! would compute: its checked arithmetic of 64 bits, division and remainder
//! truncating as Rust's. Where the VM would fail (an overflow, a division by
//! zero) nothing is folded, so that the script still fails there. A name bound
//! in the function (a parameter, a local, a field) is never read as a constant.

use std::collections::{HashMap, HashSet};

use crate::ast::visit::{AstVisitorMut, NameKind, walk_expr_mut};
use crate::ast::{BinaryOp, ContractAst, Expr, ExprKind};
use crate::span::Span;

pub(super) fn fold_constant_arithmetic<'i>(contract: &ContractAst<'i>, constants: &HashMap<String, Expr<'i>>) -> ContractAst<'i> {
    let mut contract = contract.clone();
    let fields: Vec<String> = contract.fields.iter().map(|field| field.name.clone()).collect();
    for function in contract.functions.iter_mut() {
        let mut bound = Bound { names: fields.iter().cloned().collect() };
        for param in function.params.iter_mut() {
            bound.names.insert(param.name.clone());
        }
        for statement in function.body.iter_mut() {
            bound.visit_statement(statement);
        }
        let mut folder = Folder { constants, bound: &bound.names };
        for statement in function.body.iter_mut() {
            folder.visit_statement(statement);
        }
    }
    contract
}

struct Bound {
    names: HashSet<String>,
}

impl<'i> AstVisitorMut<'i> for Bound {
    fn visit_name(&mut self, name: &mut String, kind: NameKind, _span: Span<'i>) {
        if matches!(
            kind,
            NameKind::Parameter | NameKind::LocalBinding | NameKind::LoopBinding | NameKind::StateBinding | NameKind::AssignmentTarget
        ) {
            self.names.insert(name.clone());
        }
    }
}

struct Folder<'a, 'i> {
    constants: &'a HashMap<String, Expr<'i>>,
    bound: &'a HashSet<String>,
}

impl<'i> Folder<'_, 'i> {
    fn int_of(&self, expr: &Expr<'i>, depth: usize) -> Option<i64> {
        if depth > 32 {
            return None;
        }
        match &expr.kind {
            ExprKind::Int(value) => Some(*value),
            ExprKind::Identifier(name) if !self.bound.contains(name) => self.int_of(self.constants.get(name)?, depth + 1),
            ExprKind::Binary { op, left, right } => fold(*op, self.int_of(left, depth + 1)?, self.int_of(right, depth + 1)?),
            _ => None,
        }
    }
}

/// What the VM computes, where it computes it without failing.
fn fold(op: BinaryOp, a: i64, b: i64) -> Option<i64> {
    let value = match op {
        BinaryOp::Add => a.checked_add(b),
        BinaryOp::Sub => a.checked_sub(b),
        BinaryOp::Mul => a.checked_mul(b),
        BinaryOp::Div => a.checked_div(b),
        BinaryOp::Mod => a.checked_rem(b),
        _ => None,
    }?;
    // A script number is a sign and up to 63 bits.
    (value != i64::MIN).then_some(value)
}

impl<'i> AstVisitorMut<'i> for Folder<'_, 'i> {
    fn visit_expr(&mut self, expr: &mut Expr<'i>) {
        walk_expr_mut(self, expr);
        if let ExprKind::Binary { op, left, right } = &expr.kind
            && let (Some(a), Some(b)) = (self.int_of(left, 0), self.int_of(right, 0))
            && let Some(value) = fold(*op, a, b)
        {
            *expr = Expr::new(ExprKind::Int(value), expr.span);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn int(v: i64) -> Expr<'static> {
        Expr::new(ExprKind::Int(v), Span::default())
    }

    fn bin(op: BinaryOp, a: Expr<'static>, b: Expr<'static>) -> Expr<'static> {
        Expr::new(ExprKind::Binary { op, left: Box::new(a), right: Box::new(b) }, Span::default())
    }

    fn folded(mut expr: Expr<'static>, constants: &HashMap<String, Expr<'static>>, bound: &HashSet<String>) -> Expr<'static> {
        Folder { constants, bound }.visit_expr(&mut expr);
        expr
    }

    #[test]
    fn literals_and_constants_fold() {
        let mut constants = HashMap::new();
        constants.insert("STATE_AT".to_string(), int(2));
        constants.insert("TWICE".to_string(), bin(BinaryOp::Mul, Expr::identifier("STATE_AT"), int(2)));
        let bound = HashSet::new();
        assert_eq!(folded(bin(BinaryOp::Add, Expr::identifier("STATE_AT"), int(32)), &constants, &bound).kind, ExprKind::Int(34));
        assert_eq!(folded(bin(BinaryOp::Sub, Expr::identifier("TWICE"), int(5)), &constants, &bound).kind, ExprKind::Int(-1));
        assert_eq!(folded(bin(BinaryOp::Div, int(-7), int(2)), &constants, &bound).kind, ExprKind::Int(-3));
        assert_eq!(folded(bin(BinaryOp::Mod, int(-7), int(2)), &constants, &bound).kind, ExprKind::Int(-1));
    }

    #[test]
    fn what_the_vm_refuses_is_left_to_fail() {
        let constants = HashMap::new();
        let bound = HashSet::new();
        for expr in [
            bin(BinaryOp::Add, int(i64::MAX), int(1)),
            bin(BinaryOp::Mul, int(i64::MAX), int(2)),
            bin(BinaryOp::Div, int(1), int(0)),
            bin(BinaryOp::Mod, int(1), int(0)),
            bin(BinaryOp::Sub, int(-i64::MAX), int(1)),
        ] {
            assert!(matches!(folded(expr, &constants, &bound).kind, ExprKind::Binary { .. }));
        }
    }

    #[test]
    fn a_bound_name_is_not_a_constant() {
        let mut constants = HashMap::new();
        constants.insert("x".to_string(), int(2));
        let bound: HashSet<String> = ["x".to_string()].into_iter().collect();
        assert!(matches!(folded(bin(BinaryOp::Add, Expr::identifier("x"), int(1)), &constants, &bound).kind, ExprKind::Binary { .. }));
    }
}
