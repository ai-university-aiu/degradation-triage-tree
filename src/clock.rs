// Import the date type and its format - Purpose: Times carry offsets
use time::{OffsetDateTime, format_description::well_known::Rfc3339};

// Define the trait called Clock - Purpose: The only way the program learns the current time
pub trait Clock {
    // Declare asking the time - Purpose: Used only when no evaluation time is given
    fn clock_now(&self) -> OffsetDateTime;
}

// Define the structure called SystemClock - Purpose: The real clock
pub struct SystemClock;

// Implement the real clock - Purpose: Read the computer's time
impl Clock for SystemClock {
    // Define now - Purpose: Universal time
    fn clock_now(&self) -> OffsetDateTime { OffsetDateTime::now_utc() }
}

// Define the structure called FixedClock - Purpose: A clock that always says the same time
pub struct FixedClock(pub OffsetDateTime);

// Implement the constructor - Purpose: Tests write times as text
impl FixedClock {
    // Define a function called clock_fixed with a text - Purpose: Build a fixed clock from a time the caller has written, which must be valid
    pub fn clock_fixed(text: &str) -> FixedClock { FixedClock(OffsetDateTime::parse(text, &Rfc3339).expect("a fixed clock needs a valid time")) }
}

// Implement the fixed clock - Purpose: Answer with the stored time
impl Clock for FixedClock {
    // Define now - Purpose: The stored time
    fn clock_now(&self) -> OffsetDateTime { self.0 }
}
