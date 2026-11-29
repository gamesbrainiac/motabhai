//! Building queries step by step and checking what they return.
//!
//! `When` steps build a [`Query`] description; `Then` steps run it, so each
//! scenario reads as "start a query, refine it, check the result".

use cucumber::gherkin::Step;
use cucumber::{then, when};
use motabhai_core::{Filter, OrderKey, Query, Record};

use super::{column, value};
use crate::SiteWorld;

fn refine(world: &mut SiteWorld, change: impl FnOnce(Query) -> Query) {
    let query = world.query.take().expect("no query was started");
    world.query = Some(change(query));
}

#[when(expr = "I query the children of {string}")]
fn children(world: &mut SiteWorld, path: String) {
    world.query = Some(Query::children(path));
}

#[when(expr = "I order by {string}")]
fn order_by(world: &mut SiteWorld, keys: String) {
    let keys: Vec<OrderKey> = keys.split(',').map(|k| OrderKey::parse(k.trim())).collect();
    refine(world, |q| q.order_by(keys));
}

#[when(regex = r"^I keep records where (\S+) (==|!=|<|<=|>|>=|contains) (.+)$")]
fn keep_where(world: &mut SiteWorld, field: String, op: String, literal: String) {
    refine(world, |q| q.filter(comparison(&field, &op, &literal)));
}

#[when(regex = r"^I drop records where (\S+) (==|!=|<|<=|>|>=|contains) (.+)$")]
fn drop_where(world: &mut SiteWorld, field: String, op: String, literal: String) {
    let filter = Filter::Not(Box::new(comparison(&field, &op, &literal)));
    refine(world, |q| q.filter(filter));
}

#[when(expr = "I keep records where {word} is set")]
fn keep_truthy(world: &mut SiteWorld, field: String) {
    refine(world, |q| q.filter(Filter::truthy(field)));
}

/// Each row is `field | op | value`; a record is kept if any row matches.
#[when("I keep records matching any of:")]
fn keep_any(world: &mut SiteWorld, step: &Step) {
    let any = super::rows(step, false)
        .iter()
        .map(|row| comparison(&row[0], &row[1], &row[2]))
        .collect();
    refine(world, |q| q.filter(Filter::Or(any)));
}

fn comparison(field: &str, op: &str, literal: &str) -> Filter {
    let v = value(literal);
    match op {
        "==" => Filter::eq(field, v),
        "!=" => Filter::ne(field, v),
        "<" => Filter::lt(field, v),
        "<=" => Filter::le(field, v),
        ">" => Filter::gt(field, v),
        ">=" => Filter::ge(field, v),
        "contains" => Filter::contains(field, v),
        _ => panic!("unknown operator {op:?}"),
    }
}

#[when(expr = "I limit it to {int}")]
fn limit(world: &mut SiteWorld, n: usize) {
    refine(world, |q| q.limit(n));
}

#[when(expr = "I skip {int}")]
fn offset(world: &mut SiteWorld, n: usize) {
    refine(world, |q| q.offset(n));
}

#[when("I include hidden records")]
fn include_hidden(world: &mut SiteWorld) {
    refine(world, |q| q.include_hidden(true));
}

#[when("I include undiscoverable records")]
fn include_undiscoverable(world: &mut SiteWorld) {
    refine(world, |q| q.include_undiscoverable(true));
}

#[then("the query returns, in order:")]
fn returns(world: &mut SiteWorld, step: &Step) {
    let actual: Vec<&str> = world
        .query()
        .all(world.db())
        .into_iter()
        .map(Record::path)
        .collect();
    assert_eq!(actual, column(step));
}

#[then("the query returns nothing")]
fn returns_nothing(world: &mut SiteWorld) {
    let actual: Vec<&str> = world
        .query()
        .all(world.db())
        .into_iter()
        .map(Record::path)
        .collect();
    assert!(actual.is_empty(), "the query returned {actual:?}");
}

#[then(expr = "the query counts {int} record(s)")]
fn counts(world: &mut SiteWorld, n: usize) {
    assert_eq!(world.query().count(world.db()), n);
}

#[then(expr = "the first result is {string}")]
fn first_is(world: &mut SiteWorld, path: String) {
    let first = world.query().first(world.db()).map(Record::path);
    assert_eq!(first, Some(path.as_str()));
}

#[then("there is no first result")]
fn no_first(world: &mut SiteWorld) {
    let first = world.query().first(world.db()).map(Record::path);
    assert_eq!(first, None);
}
