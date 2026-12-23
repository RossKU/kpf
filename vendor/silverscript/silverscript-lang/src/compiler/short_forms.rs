//! KPF: statements of one effect written as one expression, before codegen.
//!
//! - `int x = 0; if (c) { x = 1; }` is `int x` the number of c, and where x is
//!   only ever 0 or 1, `if (c) { x = 1; }` is x or c.
//! - `if (x < e) { x = e; }` is the greater of x and e, and with `>` the lesser
//!   (`e` is computed by the condition whatever it finds, so what fails still
//!   fails; it does not read x). MAX writes the number in its shortest form, and
//!   the source sees a number's form through a `temporal`, so an entry that has
//!   one keeps the `if`.
//! - `if (x < 0) { x = 0 - x; }` is the size of x.
//!
//! - The address of a redeem script is its constant head, then the script hashed
//!   onto it: nothing is turned about.
//!
//! The calls written here (`MAX`, `MIN`, `ABS`, `OR`, `AS_NUMBER`, `P2SH`) are
//! names no source can say (`compile/expression/builtin.rs`).

use std::collections::{HashMap, HashSet};

use crate::ast::visit::{AstVisitorMut, NameKind, walk_expr_mut, walk_statement_mut};
use crate::ast::{BinaryOp, ContractAst, Expr, ExprKind, FunctionAst, Statement, TypeBase, TypeRef, UnaryOp};
use crate::span::Span;

pub(super) const MAX: &str = "#max";
pub(super) const MIN: &str = "#min";
pub(super) const ABS: &str = "#abs";
pub(super) const OR: &str = "#or";
pub(super) const AS_NUMBER: &str = "#number";
pub(super) const P2SH: &str = "#p2sh";

pub(super) fn shorten<'i>(contract: &ContractAst<'i>) -> ContractAst<'i> {
    let mut contract = contract.clone();
    for function in contract.functions.iter_mut() {
        let forms = Forms {
            flags: flags_of(&function.body, function.params.iter().map(|param| param.name.as_str())),
            numbers: !has_temporal(function),
        };
        let body = std::mem::take(&mut function.body);
        function.body = block(body, &forms);
        for statement in function.body.iter_mut() {
            Addresses.visit_statement(statement);
        }
    }
    contract
}

struct Addresses;

impl<'i> AstVisitorMut<'i> for Addresses {
    fn visit_expr(&mut self, expr: &mut Expr<'i>) {
        walk_expr_mut(self, expr);
        if let ExprKind::New { name, .. } = &mut expr.kind
            && name == "ScriptPubKeyP2SHFromRedeemScript"
        {
            *name = P2SH.to_string();
        }
    }
}

/// What of an entry may be written shorter.
struct Forms {
    /// The names that are only ever the number 0 or 1.
    flags: HashSet<String>,
    /// Whether nothing in the entry can tell one form of a number from another.
    numbers: bool,
}

/// Whether an entry holds a `temporal`, defined or cast: `byte[]` of one shows
/// the bytes its number was given in, and `byte[]` of an `int` is refused.
fn has_temporal(function: &FunctionAst<'_>) -> bool {
    struct Find(bool);
    impl<'i> AstVisitorMut<'i> for Find {
        fn visit_type(&mut self, type_ref: &TypeRef, _span: Span<'i>) {
            self.0 |= matches!(type_ref.base, TypeBase::Temporal);
        }
        fn visit_expr(&mut self, expr: &mut Expr<'i>) {
            self.0 |= matches!(&expr.kind, ExprKind::Call { name, .. } if name.starts_with("temporal"));
            walk_expr_mut(self, expr);
        }
    }
    let mut find = Find(false);
    find.visit_function(&mut function.clone());
    find.0
}

/// The names every definition and assignment of which, in the function, is the
/// number 0 or 1, defined as `int`: a `byte` of nothing is one byte, and the
/// number 0 is none.
fn flags_of<'a, 'i>(body: &[Statement<'i>], params: impl Iterator<Item = &'a str>) -> HashSet<String> {
    struct Writes(HashMap<String, bool>);
    impl Writes {
        fn write(&mut self, name: &str, flag: bool) {
            *self.0.entry(name.to_string()).or_insert(true) &= flag;
        }
    }
    impl<'i> AstVisitorMut<'i> for Writes {
        fn visit_statement(&mut self, statement: &mut Statement<'i>) {
            match &mut *statement {
                Statement::VariableDefinition { name, expr, type_ref, .. } => {
                    let int = matches!(type_ref.base, TypeBase::Int) && type_ref.array_dims.is_empty();
                    let flag = int && matches!(expr.as_ref().map(|e| &e.kind), Some(ExprKind::Int(0 | 1)));
                    self.write(name, flag);
                }
                Statement::Assign { name, expr, .. } => {
                    let flag = matches!(expr.kind, ExprKind::Int(0 | 1));
                    self.write(name, flag);
                }
                Statement::Block { .. }
                | Statement::If { .. }
                | Statement::Require { .. }
                | Statement::RequireAgeDaa { .. }
                | Statement::RequireTxDaa { .. }
                | Statement::RequireTxTime { .. } => {}
                other => {
                    // Whatever else binds or assigns a name writes any value.
                    struct Bound(Vec<String>);
                    impl<'i> AstVisitorMut<'i> for Bound {
                        fn visit_name(&mut self, name: &mut String, _kind: NameKind, _span: Span<'i>) {
                            self.0.push(name.clone());
                        }
                    }
                    let mut bound = Bound(vec![]);
                    bound.visit_statement(&mut other.clone());
                    for name in bound.0 {
                        self.write(&name, false);
                    }
                }
            }
            walk_statement_mut(self, statement);
        }
    }
    let mut writes = Writes(params.map(|name| (name.to_string(), false)).collect());
    for statement in body {
        writes.visit_statement(&mut statement.clone());
    }
    writes.0.into_iter().filter_map(|(name, flag)| flag.then_some(name)).collect()
}

fn reads(expr: &Expr<'_>, of: &str) -> bool {
    struct Reads<'a>(&'a str, bool);
    impl<'i> AstVisitorMut<'i> for Reads<'_> {
        fn visit_name(&mut self, name: &mut String, kind: NameKind, _span: Span<'i>) {
            if matches!(kind, NameKind::IdentifierExpr) && name == self.0 {
                self.1 = true;
            }
        }
    }
    let mut found = Reads(of, false);
    found.visit_expr(&mut expr.clone());
    found.1
}

/// Whether an expression is the VM's own true or false.
pub(super) fn is_condition(expr: &Expr<'_>) -> bool {
    match &expr.kind {
        ExprKind::Binary { op, .. } => matches!(
            op,
            BinaryOp::Or | BinaryOp::And | BinaryOp::Eq | BinaryOp::Ne | BinaryOp::Lt | BinaryOp::Le | BinaryOp::Gt | BinaryOp::Ge
        ),
        ExprKind::Unary { op: UnaryOp::Not, .. } => true,
        _ => false,
    }
}

fn call<'i>(name: &str, args: Vec<Expr<'i>>, span: Span<'i>) -> Expr<'i> {
    Expr::new(ExprKind::Call { name: name.to_string(), args, name_span: span }, span)
}

fn is_name(expr: &Expr<'_>, name: &str) -> bool {
    matches!(&expr.kind, ExprKind::Identifier(n) if n == name)
}

/// The same expression, wherever each was written.
fn same(a: &Expr<'_>, b: &Expr<'_>) -> bool {
    format!("{:?}", bare(a)) == format!("{:?}", bare(b))
}

fn bare<'i>(expr: &Expr<'i>) -> Expr<'i> {
    struct Bare;
    impl<'i> AstVisitorMut<'i> for Bare {
        fn visit_span(&mut self, span: &mut Span<'i>) {
            *span = Span::default();
        }
    }
    let mut expr = expr.clone();
    Bare.visit_expr(&mut expr);
    expr
}

/// What `if (condition) { x = value; }` leaves in x, as one expression.
fn assigned<'i>(condition: &Expr<'i>, x: &str, value: &Expr<'i>, forms: &Forms, span: Span<'i>) -> Option<Expr<'i>> {
    if forms.numbers
        && let ExprKind::Binary { op, left, right } = &condition.kind
    {
        // x against another number: `less` where the condition is that x is
        // the lesser.
        let other = if is_name(left, x) {
            Some((right, matches!(op, BinaryOp::Lt | BinaryOp::Le), matches!(op, BinaryOp::Gt | BinaryOp::Ge)))
        } else if is_name(right, x) {
            Some((left, matches!(op, BinaryOp::Gt | BinaryOp::Ge), matches!(op, BinaryOp::Lt | BinaryOp::Le)))
        } else {
            None
        };
        if let Some((other, less, more)) = other
            && (less || more)
            && !reads(other, x)
        {
            if same(other, value) {
                return Some(call(if less { MAX } else { MIN }, vec![Expr::identifier(x), (**other).clone()], span));
            }
            if less
                && matches!(other.kind, ExprKind::Int(0))
                && let ExprKind::Binary { op: BinaryOp::Sub, left, right } = &value.kind
                && matches!(left.kind, ExprKind::Int(0))
                && is_name(right, x)
            {
                return Some(call(ABS, vec![Expr::identifier(x)], span));
            }
        }
    }
    if forms.flags.contains(x) && matches!(value.kind, ExprKind::Int(1)) && is_condition(condition) && !reads(condition, x) {
        return Some(call(OR, vec![Expr::identifier(x), condition.clone()], span));
    }
    None
}

fn block<'i>(statements: Vec<Statement<'i>>, forms: &Forms) -> Vec<Statement<'i>> {
    let mut out: Vec<Statement<'i>> = Vec::with_capacity(statements.len());
    for statement in statements {
        match statement {
            Statement::Block { body, span } => out.push(Statement::Block { body: block(body, forms), span }),
            Statement::If { condition, then_branch, else_branch, span, then_span, else_span } => {
                let then_branch = block(then_branch, forms);
                let else_branch = else_branch.map(|branch| block(branch, forms));
                if else_branch.is_none()
                    && let [Statement::Assign { name, expr: value, span: assign_span, name_span }] = then_branch.as_slice()
                {
                    // The flag just defined as 0.
                    if matches!(value.kind, ExprKind::Int(1))
                        && is_condition(&condition)
                        && !reads(&condition, name)
                        && let Some(Statement::VariableDefinition { type_ref, name: defined, expr: Some(first), .. }) = out.last_mut()
                        && defined == name
                        && matches!(first.kind, ExprKind::Int(0))
                        && matches!(type_ref.base, TypeBase::Int)
                        && type_ref.array_dims.is_empty()
                    {
                        *first = call(AS_NUMBER, vec![condition], span);
                        continue;
                    }
                    if let Some(expr) = assigned(&condition, name, value, forms, span) {
                        out.push(Statement::Assign { name: name.clone(), expr, span: *assign_span, name_span: *name_span });
                        continue;
                    }
                }
                out.push(Statement::If { condition, then_branch, else_branch, span, then_span, else_span });
            }
            other => out.push(other),
        }
    }
    out
}
