use super::*;

struct Endpoint<'a> {
    token: Token<'a>,
    reference: BodyRef,
}
pub(super) struct Pending<'a> {
    line: usize,
    from: Option<Endpoint<'a>>,
    to: Option<Endpoint<'a>>,
    operator: Token<'a>,
    kind: Option<AspectKind>,
    valid: bool,
}

impl<'a> Line<'a, '_> {
    pub(super) fn malformed(&mut self, op: Token<'_>) {
        self.error(
            op.column,
            format!("malformed aspect '{}'; write it as -90-", op.text),
        );
    }
    fn endpoint(&mut self, t: Token<'a>, wheel: usize) -> Option<Endpoint<'a>> {
        let Some(body) = Body::from_name(t.text) else {
            self.error(t.column, format!("unknown body '{}'", t.text));
            return None;
        };
        Some(Endpoint {
            token: t,
            reference: BodyRef { wheel, body },
        })
    }
    pub(super) fn aspect(
        &mut self,
        first: Token<'a>,
        [left, right]: [usize; 2],
    ) -> Option<Pending<'a>> {
        let before = self.diagnostics.len();
        let operator = self.argument(first);
        let Some(value) = operator
            .text
            .strip_prefix('-')
            .and_then(|v| v.strip_suffix('-'))
            .filter(|v| !v.is_empty())
        else {
            self.malformed(operator);
            return None;
        };
        let from = self.endpoint(first, left);
        let kind = policy::parse_kind(value);
        if kind.is_none() {
            self.error(
                operator.column,
                if ascii_digits(value) {
                    format!("unknown aspect angle {value}")
                } else {
                    format!("unknown aspect '{}'", operator.text)
                },
            );
        }
        let to = if let Some(last) = self.next_token() {
            self.endpoint(last, right)
        } else {
            self.error(operator.end_column(), "expected body");
            None
        };
        self.finish("aspect");
        Some(Pending {
            line: self.number,
            from,
            to,
            kind,
            valid: self.diagnostics.len() == before,
            operator,
        })
    }
}

pub(super) fn validate(
    pending: Vec<Pending<'_>>,
    layer: &mut Layer,
    chart: &Chart,
    errors: &mut Vec<Diagnostic>,
    valid_header: bool,
) {
    let mut orbs = BTreeMap::new();
    let mut pairs = BTreeMap::new();
    let global = &chart.settings.filter;
    let offset: usize = chart.layers.iter().map(|l| l.lines.len()).sum();

    for Pending {
        line,
        from,
        to,
        operator,
        kind,
        valid,
    } in pending
    {
        let mut error =
            |column, message: String| errors.push(Diagnostic::new(line, column, message));
        if layer.mode == Some(Mode::Auto) {
            error(
                operator.column,
                "manual aspects are not allowed in mode auto".into(),
            );
        }
        if !valid_header {
            continue;
        }
        let mut lookup = |e: &Endpoint<'_>| {
            let position =
                chart.wheels[e.reference.wheel].positions[e.reference.body as usize].as_ref();
            if position.is_none() {
                error(
                    e.token.column,
                    format!("aspect refers to '{}', which is not placed", e.token.text),
                );
            }
            position
        };
        let a = from.as_ref().and_then(&mut lookup);
        let b = to.as_ref().and_then(lookup);
        let (Some(from), Some(to)) = (from, to) else {
            continue;
        };
        let first = from.token.text;
        let last = to.token.text;
        if from.reference == to.reference {
            error(to.token.column, format!("aspect of '{first}' with itself"));
            continue;
        }
        let Some((a, b)) = a.zip(b) else { continue };
        let Some(kind) = kind else { continue };
        if !valid || layer.mode == Some(Mode::Auto) {
            continue;
        }
        let mut pair = [from.reference, to.reference];
        pair.sort_by_key(|r| (r.wheel, r.body as usize));
        let key = pair.map(|r| (r.wheel, r.body as usize));
        if let Some(n) = pairs.get(&key) {
            errors.push(Diagnostic::new(
                line,
                from.token.column,
                format!("duplicate aspect '{first}'–'{last}' (first defined on line {n})"),
            ));
            continue;
        }
        pairs.insert(key, line);
        let orb = orbs
            .entry(kind)
            .or_insert_with(|| crate::aspects::Orb::new(kind, global, &layer.filter));
        if let Err(message) = crate::aspects::validate_orb(a, b, kind, orb) {
            errors.push(Diagnostic::new(
                line,
                operator.column,
                format!("aspect '{first}' {} '{last}' {message}", operator.text),
            ));
            continue;
        }
        let aspect = Aspect {
            id: offset + layer.lines.len(),
            line,
            from: from.reference,
            to: to.reference,
            kind,
        };
        layer.lines.push(aspect);
    }
}
