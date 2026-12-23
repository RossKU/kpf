//! KPF: integer arithmetic of constants done once, at compile time.
//!
//! `a op b` where both sides are integer literals, constants of the contract
//! or such arithmetic, and `op` is `+ - * / %`, becomes the literal the VM
//! would compute: its checked arithmetic of 64 bits, division and remainder
//! truncating as Rust's. Where the VM would fail (an overflow, a division by
//! zero) nothing is folded, so that the script still fails there. A name bound
//! in the function (a parameter, a local, a field) is never read as a constant.
//!
//! A comparison of two such integers becomes the boolean the VM would find, and
//! an `if` on a constant keeps the branch it takes. So a script compiled with a
//! constant of its constructor holds the statements it runs and no others, and
//! an iteration of an unrolled loop holds what its index asks. A local integer
//! whose value is such a constant and that nothing assigns is read as that
//! constant (a loop's index among them) and holds no place on the stack; one
//! assigned over before anything reads it takes the second value; and a sum
//! with nothing, or a product with one, of a number the VM computed is that
//! number.

use std::collections::{HashMap, HashSet};

use crate::ast::visit::{AstVisitorMut, NameKind, walk_expr_mut};
use crate::ast::{BinaryOp, ContractAst, Expr, ExprKind, Statement, TypeBase, UnaryOp, UnarySuffixKind};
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
        // (A branch settled away may have held the one assignment of a local.)
        for _ in 0..4 {
            let mut folder = Folder { constants, bound: &bound.names, locals: HashMap::new() };
            let body = std::mem::take(&mut function.body);
            function.body = folder.block(body);
        }
    }
    contract
}

/// Every name `statements` assign, in a statement inside them too.
fn assigned(statements: &[Statement<'_>]) -> HashSet<String> {
    struct Assigned(HashSet<String>);
    impl<'i> AstVisitorMut<'i> for Assigned {
        fn visit_name(&mut self, name: &mut String, kind: NameKind, _span: Span<'i>) {
            if matches!(kind, NameKind::AssignmentTarget) {
                self.0.insert(name.clone());
            }
        }
    }
    let mut found = Assigned(HashSet::new());
    for statement in statements {
        found.visit_statement(&mut statement.clone());
    }
    found.0
}

/// Whether a statement defines a name of its own block.
fn defines(statement: &Statement<'_>) -> bool {
    !matches!(
        statement,
        Statement::Require { .. }
            | Statement::RequireAgeDaa { .. }
            | Statement::RequireTxDaa { .. }
            | Statement::RequireTxTime { .. }
            | Statement::Assign { .. }
            | Statement::Block { .. }
            | Statement::If { .. }
    )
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
    /// The locals in scope read as constants.
    locals: HashMap<String, i64>,
}

impl<'i> Folder<'_, 'i> {
    fn int_of(&self, expr: &Expr<'i>, depth: usize) -> Option<i64> {
        if depth > 32 {
            return None;
        }
        match &expr.kind {
            ExprKind::Int(value) => Some(*value),
            ExprKind::Identifier(name) if self.locals.contains_key(name) => self.locals.get(name).copied(),
            ExprKind::Identifier(name) if !self.bound.contains(name) => self.int_of(self.constants.get(name)?, depth + 1),
            ExprKind::Binary { op, left, right } => fold(*op, self.int_of(left, depth + 1)?, self.int_of(right, depth + 1)?),
            _ => None,
        }
    }

    /// A block's statements with what is constant in them settled.
    fn block(&mut self, statements: Vec<Statement<'i>>) -> Vec<Statement<'i>> {
        let outer = self.locals.clone();
        let mut out = Vec::with_capacity(statements.len());
        let mut rest: std::collections::VecDeque<_> = statements.into();
        while let Some(mut statement) = rest.pop_front() {
            match statement {
                Statement::Block { body, span } => {
                    let body = self.block(body);
                    // A block that defines nothing of its own is its statements.
                    if body.iter().any(defines) {
                        out.push(Statement::Block { body, span });
                    } else {
                        out.extend(body);
                    }
                }
                Statement::If { mut condition, then_branch, else_branch, span, then_span, else_span } => {
                    self.visit_expr(&mut condition);
                    if let ExprKind::Bool(taken) = condition.kind {
                        let body = if taken { then_branch } else { else_branch.unwrap_or_default() };
                        if !body.is_empty() {
                            rest.push_front(Statement::Block { body, span });
                        }
                        continue;
                    }
                    let then_branch = self.block(then_branch);
                    let else_branch = else_branch.map(|branch| self.block(branch)).filter(|branch| !branch.is_empty());
                    out.push(Statement::If { condition, then_branch, else_branch, span, then_span, else_span });
                }
                _ => {
                    self.visit_statement(&mut statement);
                    // A value assigned over at once, unread, is the first.
                    if let Statement::VariableDefinition { name, expr: Some(first), .. } = &mut statement
                        && matches!(first.kind, ExprKind::Int(_))
                        && let Some(Statement::Assign { name: again, expr, .. }) = rest.front()
                        && again == name
                        && !reads(expr, name)
                    {
                        *first = expr.clone();
                        rest.pop_front();
                        self.visit_expr(first);
                    }
                    // A requirement that holds asks nothing.
                    if let Statement::Require { expr, .. } = &statement
                        && matches!(expr.kind, ExprKind::Bool(true))
                    {
                        continue;
                    }
                    if let Statement::VariableDefinition { type_ref, name, expr: Some(expr), .. } = &statement {
                        self.locals.remove(name);
                        if matches!(type_ref.base, TypeBase::Int)
                            && type_ref.array_dims.is_empty()
                            && let ExprKind::Int(value) = expr.kind
                            && !assigned(rest.make_contiguous()).contains(name)
                        {
                            self.locals.insert(name.clone(), value);
                            continue;
                        }
                    }
                    out.push(statement);
                }
            }
        }
        self.locals = outer;
        out
    }
}

fn reads(expr: &Expr<'_>, of: &str) -> bool {
    struct Reads<'a>(&'a str, bool);
    impl<'i> AstVisitorMut<'i> for Reads<'_> {
        fn visit_name(&mut self, name: &mut String, kind: NameKind, _span: Span<'i>) {
            self.1 |= matches!(kind, NameKind::IdentifierExpr) && name == self.0;
        }
    }
    let mut found = Reads(of, false);
    found.visit_expr(&mut expr.clone());
    found.1
}

/// What arithmetic with a constant that changes nothing leaves: `x + 0`,
/// `x - 0` and `x * 1` are x where x is a number the VM computed. A name or a
/// cast may hold more than eight bytes, which the arithmetic refuses, or a
/// number in a longer form, which it writes in its shortest.
fn same_number<'i>(op: BinaryOp, left: &Expr<'i>, right: &Expr<'i>) -> Option<Expr<'i>> {
    let is = |expr: &Expr<'i>, n: i64| matches!(expr.kind, ExprKind::Int(v) if v == n);
    let of = match op {
        BinaryOp::Add | BinaryOp::Sub if is(right, 0) => left,
        BinaryOp::Add if is(left, 0) => right,
        BinaryOp::Mul if is(right, 1) => left,
        BinaryOp::Mul if is(left, 1) => right,
        _ => return None,
    };
    computed(of).then(|| of.clone())
}

/// Whether an expression leaves a number the VM computed: of up to eight
/// bytes, in its shortest form.
fn computed(expr: &Expr<'_>) -> bool {
    match &expr.kind {
        ExprKind::Int(_) | ExprKind::UnarySuffix { kind: UnarySuffixKind::Length, .. } => true,
        ExprKind::Unary { op, .. } => matches!(op, UnaryOp::Neg),
        ExprKind::Binary { op, .. } => {
            matches!(op, BinaryOp::Add | BinaryOp::Sub | BinaryOp::Mul | BinaryOp::Div | BinaryOp::Mod)
        }
        _ => false,
    }
}

/// Whether an expression leaves the VM's own true or false: 1 or nothing.
fn vms_own(expr: &Expr<'_>) -> bool {
    match &expr.kind {
        ExprKind::Bool(_) => true,
        ExprKind::Call { name, .. } => matches!(name.as_str(), "checkSig" | "checkSigEcdsa" | "checkMsgSig" | "checkMsgSigEcdsa"),
        _ => super::short_forms::is_condition(expr),
    }
}

/// What the VM finds of a comparison of two integers.
fn compared(op: BinaryOp, a: i64, b: i64) -> Option<bool> {
    match op {
        BinaryOp::Eq => Some(a == b),
        BinaryOp::Ne => Some(a != b),
        BinaryOp::Lt => Some(a < b),
        BinaryOp::Le => Some(a <= b),
        BinaryOp::Gt => Some(a > b),
        BinaryOp::Ge => Some(a >= b),
        _ => None,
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
        if let ExprKind::Identifier(name) = &expr.kind
            && let Some(value) = self.locals.get(name)
        {
            *expr = Expr::new(ExprKind::Int(*value), expr.span);
            return;
        }
        if let ExprKind::Unary { op: UnaryOp::Not, expr: inner } = &expr.kind
            && let ExprKind::Bool(value) = inner.kind
        {
            *expr = Expr::new(ExprKind::Bool(!value), expr.span);
            return;
        }
        let ExprKind::Binary { op, left, right } = &expr.kind else { return };
        if let (Some(a), Some(b)) = (self.int_of(left, 0), self.int_of(right, 0)) {
            if let Some(value) = fold(*op, a, b) {
                *expr = Expr::new(ExprKind::Int(value), expr.span);
            } else if let Some(value) = compared(*op, a, b) {
                *expr = Expr::new(ExprKind::Bool(value), expr.span);
            }
            return;
        }
        if let Some(of) = same_number(*op, left, right) {
            *expr = of;
            return;
        }
        // `and` with true and `or` with false are the other side, which is
        // still computed, where that is the VM's own true or false: a bool the
        // witness gives may be 0x02 or 0x80, and `and` writes 1 or nothing. The other two are left: the VM computes both sides
        // and fails where either does.
        let of = match (op, &left.kind, &right.kind) {
            (BinaryOp::And, ExprKind::Bool(true), _) | (BinaryOp::Or, ExprKind::Bool(false), _) if vms_own(right) => Some((**right).clone()),
            (BinaryOp::And, _, ExprKind::Bool(true)) | (BinaryOp::Or, _, ExprKind::Bool(false)) if vms_own(left) => Some((**left).clone()),
            (BinaryOp::And, ExprKind::Bool(false), ExprKind::Bool(_)) => Some(Expr::new(ExprKind::Bool(false), expr.span)),
            (BinaryOp::Or, ExprKind::Bool(true), ExprKind::Bool(_)) => Some(Expr::new(ExprKind::Bool(true), expr.span)),
            _ => None,
        };
        if let Some(of) = of {
            *expr = of;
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
        Folder { constants, bound, locals: HashMap::new() }.visit_expr(&mut expr);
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
