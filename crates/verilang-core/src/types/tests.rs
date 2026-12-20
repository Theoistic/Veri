use super::*;
use crate::num::Int;
use crate::syntax::Span;

fn field(name: &str) -> Ident {
    Ident::new(name, Span::default())
}

fn record(fields: &[(&str, Type)]) -> Type {
    Type::Record(fields.iter().map(|(n, t)| (field(n), t.clone())).collect())
}

#[test]
fn weekday_is_registered_first() {
    let types = Types::new();
    assert_eq!(types.by_name("Weekday"), Some(TypeId::WEEKDAY));
    assert_eq!(types.value_by_name("monday"), Some((TypeId::WEEKDAY, 0)));
    assert_eq!(types.value_by_name("sunday"), Some((TypeId::WEEKDAY, 6)));
    assert_eq!(types.value_name(TypeId::WEEKDAY, 2), Some("wednesday"));
    assert_eq!(types.value_name(TypeId::WEEKDAY, 7), None);
    assert_eq!(types.value_count(TypeId::WEEKDAY), 7);
    assert!(types.get(TypeId::WEEKDAY).is_some_and(|t| t.builtin));
}

#[test]
fn declared_types_and_their_values() {
    let mut types = Types::new();
    let pet = types.declare("Pet", &["cat", "dog", "fish"]).unwrap();
    assert_ne!(pet, TypeId::WEEKDAY);
    assert_eq!(types.type_name(pet), "Pet");
    assert_eq!(types.value_by_name("dog"), Some((pet, 1)));
    assert_eq!(types.value_by_name("cow"), None);
    assert_eq!(
        types.declare("Pet", &["cow"]),
        Err(DeclareError::TypeTaken("Pet".into()))
    );
    assert_eq!(
        types.declare("Day", &["monday"]),
        Err(DeclareError::ValueTaken("monday".into()))
    );
    assert_eq!(
        types.declare("Twice", &["x", "y", "x"]),
        Err(DeclareError::ValueTaken("x".into()))
    );
    // A refused declaration leaves nothing behind.
    assert_eq!(types.by_name("Twice"), None);
    assert_eq!(types.value_by_name("y"), None);
    assert_eq!(types.all().len(), 2);
}

#[test]
fn types_as_messages_write_them() {
    let mut types = Types::new();
    let pet = types.declare("Pet", &["cat"]).unwrap();
    let cases = [
        (Type::Number, "Number"),
        (Type::list(Type::Int), "List of Int"),
        (Type::list(Type::list(Type::Nat)), "List of List of Nat"),
        (Type::set(Type::Text), "Set of Text"),
        (Type::map(Type::Text, Type::Number), "Map of Text to Number"),
        (
            Type::map(Type::list(Type::Text), Type::Number),
            "Map of List of Text to Number",
        ),
        (
            record(&[("a", Type::Number), ("b", Type::Number)]),
            "(a: Number, b: Number)",
        ),
        (Type::Named(pet), "Pet"),
        (Type::Named(TypeId::WEEKDAY), "Weekday"),
        (Type::Date, "Date"),
        (Type::Moment, "Moment"),
        (Type::Offset, "Offset"),
        (Type::Bool, "Bool"),
        (Type::Range, "Range"),
    ];
    for (t, expected) in cases {
        assert_eq!(t.written(&types), expected);
    }
}

#[test]
fn whole_numbers_and_numbers() {
    use Accept::*;
    assert_eq!(accepts(&Type::Number, &Type::Int), Yes);
    assert_eq!(accepts(&Type::Number, &Type::Nat), Yes);
    assert_eq!(accepts(&Type::Int, &Type::Nat), Yes);
    assert_eq!(accepts(&Type::Int, &Type::Number), CheckWhole);
    assert_eq!(accepts(&Type::Nat, &Type::Number), CheckNat);
    assert_eq!(accepts(&Type::Nat, &Type::Int), CheckNat);
    assert_eq!(accepts(&Type::Number, &Type::Text), No);
    assert_eq!(accepts(&Type::Text, &Type::Number), No);
    assert_eq!(accepts(&Type::Bool, &Type::Bool), Yes);
    // Inside containers the item rules apply.
    assert_eq!(
        accepts(&Type::list(Type::Number), &Type::list(Type::Int)),
        Yes
    );
    assert_eq!(
        accepts(&Type::list(Type::Int), &Type::list(Type::Number)),
        CheckWhole
    );
    assert_eq!(
        accepts(&Type::set(Type::Nat), &Type::set(Type::Int)),
        CheckNat
    );
    assert_eq!(
        accepts(
            &Type::map(Type::Int, Type::Nat),
            &Type::map(Type::Number, Type::Int)
        ),
        CheckNat
    );
    assert_eq!(accepts(&Type::list(Type::Int), &Type::set(Type::Int)), No);
    assert_eq!(
        accepts(&Type::list(Type::Number), &Type::list(Type::Text)),
        No
    );
    // A range is a list of whole numbers.
    assert_eq!(accepts(&Type::list(Type::Number), &Type::Range), Yes);
    assert_eq!(accepts(&Type::list(Type::Int), &Type::Range), Yes);
    assert_eq!(accepts(&Type::list(Type::Nat), &Type::Range), CheckNat);
    assert_eq!(accepts(&Type::list(Type::Text), &Type::Range), No);
    assert_eq!(accepts(&Type::Range, &Type::list(Type::Int)), No);
    // Records: same names, same order.
    let ab = record(&[("a", Type::Number), ("b", Type::Int)]);
    assert_eq!(
        accepts(&ab, &record(&[("a", Type::Int), ("b", Type::Int)])),
        Yes
    );
    assert_eq!(
        accepts(&ab, &record(&[("a", Type::Int), ("b", Type::Number)])),
        CheckWhole
    );
    assert_eq!(
        accepts(&ab, &record(&[("b", Type::Int), ("a", Type::Int)])),
        No
    );
    assert_eq!(accepts(&ab, &record(&[("a", Type::Int)])), No);
    // The items of an empty literal fit anything.
    assert_eq!(
        accepts(&Type::list(Type::Text), &Type::list(Type::Any)),
        Yes
    );
    assert!(CheckWhole.is_accepted() && !No.is_accepted());
}

#[test]
fn conform_checks_wholeness_first() {
    let n = |s: &str| Value::Number(Rat::parse_literal(s, 100).unwrap());
    let neg = |s: &str| Value::Number(Rat::parse_literal(s, 100).unwrap().neg());
    assert_eq!(conform(&n("3"), &Type::Nat), Ok(()));
    assert_eq!(conform(&n("0"), &Type::Nat), Ok(()));
    assert!(matches!(
        conform(&neg("1.5"), &Type::Nat),
        Err(ConformError::NotWhole(_))
    ));
    assert!(matches!(
        conform(&neg("1"), &Type::Nat),
        Err(ConformError::Negative(_))
    ));
    assert!(matches!(
        conform(&n("1.5"), &Type::Int),
        Err(ConformError::NotWhole(_))
    ));
    assert_eq!(conform(&neg("1"), &Type::Int), Ok(()));
    assert_eq!(conform(&n("1.5"), &Type::Number), Ok(()));
    let list = Value::list(vec![n("1"), n("2.5")]);
    assert!(matches!(
        conform(&list, &Type::list(Type::Int)),
        Err(ConformError::NotWhole(_))
    ));
    assert_eq!(conform(&list, &Type::list(Type::Number)), Ok(()));
    // Keys and values are checked each against their own type.
    let m = Value::Map(std::rc::Rc::new([(n("1"), n("0.5"))].into_iter().collect()));
    assert_eq!(conform(&m, &Type::map(Type::Int, Type::Number)), Ok(()));
    assert!(conform(&m, &Type::map(Type::Number, Type::Int)).is_err());
    let r = Value::Range(Int::from_i64(-1), Int::from_i64(3));
    assert!(matches!(
        conform(&r, &Type::list(Type::Nat)),
        Err(ConformError::Negative(_))
    ));
    assert_eq!(conform(&r, &Type::list(Type::Int)), Ok(()));
    let empty = Value::Range(Int::from_i64(-1), Int::from_i64(-3));
    assert_eq!(conform(&empty, &Type::list(Type::Nat)), Ok(()));
    let rec = Value::record(vec![(field("a"), n("0.5"))]);
    assert!(conform(&rec, &record(&[("a", Type::Int)])).is_err());
}

#[test]
fn common_types_for_comparison() {
    assert_eq!(common(&Type::Int, &Type::Number), Some(Type::Number));
    assert_eq!(common(&Type::Nat, &Type::Int), Some(Type::Number));
    assert_eq!(common(&Type::Int, &Type::Int), Some(Type::Int));
    assert_eq!(common(&Type::Text, &Type::Number), None);
    assert_eq!(
        common(&Type::list(Type::Int), &Type::list(Type::Number)),
        Some(Type::list(Type::Number))
    );
    assert_eq!(
        common(&Type::Range, &Type::list(Type::Int)),
        Some(Type::list(Type::Int))
    );
    assert_eq!(common(&Type::Range, &Type::list(Type::Text)), None);
    assert_eq!(
        common(&Type::list(Type::Any), &Type::list(Type::Text)),
        Some(Type::list(Type::Text))
    );
    assert_eq!(
        common(&Type::Named(TypeId::WEEKDAY), &Type::Named(TypeId::WEEKDAY)),
        Some(Type::Named(TypeId::WEEKDAY))
    );
}

#[test]
fn order_and_domains() {
    let mut types = Types::new();
    let pet = types.declare("Pet", &["cat", "dog"]).unwrap();
    for t in [
        Type::Number,
        Type::Int,
        Type::Text,
        Type::Date,
        Type::Time,
        Type::Moment,
        Type::Named(pet),
    ] {
        assert!(has_order(&t), "{t:?}");
    }
    for t in [
        Type::Bool,
        Type::Range,
        Type::list(Type::Int),
        Type::list(Type::list(Type::Text)),
        record(&[("a", Type::Int), ("b", Type::Text)]),
        Type::list(record(&[("a", Type::Bool)])),
    ] {
        assert!(has_order(&t), "{t:?}");
    }
    for t in [
        Type::Offset,
        Type::set(Type::Int),
        Type::list(Type::Formula),
        Type::list(Type::set(Type::Int)),
        record(&[("a", Type::Int), ("b", Type::map(Type::Int, Type::Int))]),
        Type::map(Type::Int, Type::Int),
    ] {
        assert!(!has_order(&t), "{t:?}");
    }
    assert_eq!(domain_size(&Type::Named(pet), &types), Some(2));
    assert_eq!(domain_size(&Type::Named(TypeId::WEEKDAY), &types), Some(7));
    assert_eq!(domain_size(&Type::Bool, &types), Some(2));
    for t in [Type::Nat, Type::Int, Type::Number, Type::Text] {
        assert!(!is_finite_domain(&t, &types));
    }
    assert_eq!(
        domain_values(&Type::Named(pet), &types),
        Some(vec![Value::Named(pet, 0), Value::Named(pet, 1)])
    );
    assert_eq!(
        domain_values(&Type::Bool, &types),
        Some(vec![Value::Bool(false), Value::Bool(true)])
    );
}
