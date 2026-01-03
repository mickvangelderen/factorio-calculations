/// TryFrom but borrowed and without the blanket impl so we can have generic impls without a wrapper type.
pub trait Constraint<V>: Sized {
    type Error;

    fn check(value: &V) -> Result<Self, Self::Error>;
}

pub struct MultipleOfI64<const V: i64>;

impl<const V: i64> Constraint<i64> for MultipleOfI64<V> {
    type Error = Not<Self>;

    fn check(value: &i64) -> Result<Self, Self::Error> {
        if value % V == 0 {
            Ok(Self)
        } else {
            Err(Not(Self))
        }
    }
}

pub struct And2<C1, C2>(C1, C2);

impl<V, C1, C2> Constraint<V> for And2<C1, C2> where C1: Constraint<V>, C2: Constraint<V> {
    type Error = Or2<C1::Error, C2::Error>;
    fn check(value: &V) -> Result<Self, Self::Error> {
        let c1 = C1::check(&value).map_err(Or2::C1)?;
        let c2 = C2::check(&value).map_err(Or2::C2)?;
        Ok(Self(c1, c2))
    }
}

pub enum Or2<C1, C2> {
    C1(C1),
    C2(C2),
}

impl<V, C1, C2> Constraint<V> for Or2<C1, C2> where C1: Constraint<V>, C2: Constraint<V> {
    type Error = And2<C1::Error, C2::Error>;
    fn check(value: &V) -> Result<Self, Self::Error> {
        let not_c1 = match C1::check(value) {
            Ok(c1) => return Ok(Self::C1(c1)),
            Err(not_c1)  => not_c1,
        };
        let not_c2 = match C2::check(value) {
            Ok(c2) => return Ok(Self::C2(c2)),
            Err(not_c2)  => not_c2,
        };
        Err(And2(not_c1, not_c2))
    }
}

pub struct Not<C>(C);

impl<V, C> Constraint<V> for Not<C> where C: Constraint<V, Error = Self> {
    type Error = C;
    fn check(value: &V) -> Result<Self, Self::Error> {
        match C::check(value) {
            Ok(c1) => Err(c1),
            Err(not_c1) => Ok(not_c1),
        }
    }
}

pub struct Constrained<V, C> {
    pub value: V,
    pub constraints: C,
}

impl<V, C> Constrained<V, C> where C: Constraint<V> {
    pub fn new(value: V) -> Result<Self, C::Error> {
        let constraints = C::check(&value)?;
        Ok(Constrained {
            value,
            constraints,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constraints_work() {
        type C = And2<MultipleOfI64<2>, MultipleOfI64<3>>;
        assert!(matches!(Constrained::<_, C>::new(6), Ok(Constrained{ value: 6, constraints: And2(MultipleOfI64::<2>, MultipleOfI64::<3>) }))); 
        assert!(matches!(Constrained::<_, C>::new(5), Err(Or2::C1(Not(MultipleOfI64::<2>)))));
    }
}
