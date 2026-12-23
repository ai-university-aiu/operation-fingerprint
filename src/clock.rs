// Derive the usual traits for a date - Purpose: Allow ordering, copying and printing in tests
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
// Define the structure called CalendarDate - Purpose: Hold a year, month and day without any time zone
pub struct CalendarDate {
    // Field holding the year - Purpose: Gregorian year
    pub year: i64,
    // Field holding the month - Purpose: One to twelve
    pub month: i64,
    // Field holding the day - Purpose: One to thirty-one
    pub day: i64,
}

// Define the trait called Clock - Purpose: Let tests replace the real date so no test depends on the day it runs
pub trait Clock {
    // Declare the function that tells today's date - Purpose: The only time the core ever asks for
    fn clock_today(&self) -> CalendarDate;
}

// Define the structure called SystemClock - Purpose: Read the real date for normal runs
pub struct SystemClock;

// Define the structure called FixedClock - Purpose: Always report one chosen date, for tests and for the current date option
pub struct FixedClock(pub CalendarDate);

// Define a function called clock_days_from_date with a date - Purpose: Count days since 1970-01-01 so dates can be subtracted
pub fn clock_days_from_date(date: CalendarDate) -> i64 {
    // Shift the year so that March starts it - Purpose: Put the leap day last
    let year = if date.month <= 2 { date.year - 1 } else { date.year };
    // Compute the era - Purpose: Four-hundred-year cycles
    let era = year.div_euclid(400);
    // Compute the year within the era - Purpose: Zero to three hundred ninety-nine
    let year_of_era = year - era * 400;
    // Compute the day within the shifted year - Purpose: Zero to three hundred sixty-five
    let day_of_year = (153 * ((date.month + 9) % 12) + 2) / 5 + date.day - 1;
    // Compute the day within the era - Purpose: Combine the parts
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    // Return days since the epoch - Purpose: A plain integer
    era * 146_097 + day_of_era - 719_468
}

// Define a function called clock_date_from_days with a day count - Purpose: Convert a day count back to a date
pub fn clock_date_from_days(days: i64) -> CalendarDate {
    // Shift to the era origin - Purpose: Start at March first of year zero
    let shifted = days + 719_468;
    // Compute the era - Purpose: Four-hundred-year cycles
    let era = shifted.div_euclid(146_097);
    // Compute the day within the era - Purpose: Zero to 146096
    let day_of_era = shifted - era * 146_097;
    // Compute the year within the era - Purpose: Zero to three hundred ninety-nine
    let year_of_era = (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    // Compute the day within the year - Purpose: Zero to three hundred sixty-five
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    // Compute the shifted month - Purpose: Zero is March
    let month_shifted = (5 * day_of_year + 2) / 153;
    // Compute the day of month - Purpose: One to thirty-one
    let day = day_of_year - (153 * month_shifted + 2) / 5 + 1;
    // Compute the real month - Purpose: One to twelve
    let month = if month_shifted < 10 { month_shifted + 3 } else { month_shifted - 9 };
    // Return the date - Purpose: Adjust the year for January and February
    CalendarDate { year: year_of_era + era * 400 + if month <= 2 { 1 } else { 0 }, month, day }
}

// Define a function called clock_parse_date with a text - Purpose: Read a date written as year-month-day
pub fn clock_parse_date(text: &str) -> Option<CalendarDate> {
    // Split the text on dashes - Purpose: Three parts expected
    let parts: Vec<&str> = text.trim().split('-').collect();
    // Conditional block: anything but three parts is not a date - Purpose: Reject malformed text
    if parts.len() != 3 || parts[0].len() != 4 || parts[1].len() != 2 || parts[2].len() != 2 { return None; }
    // Parse the numbers - Purpose: Read each part
    let (year, month, day) = (parts[0].parse().ok()?, parts[1].parse().ok()?, parts[2].parse().ok()?);
    // Check ranges and a round trip - Purpose: Reject impossible dates such as February thirtieth
    let date = CalendarDate { year, month, day };
    // Return the date only when the round trip agrees - Purpose: Catches invalid days
    if (1..=12).contains(&month) && (1..=31).contains(&day) && clock_date_from_days(clock_days_from_date(date)) == date { Some(date) } else { None }
}

// Define a function called clock_format_date with a date - Purpose: Write a date as year-month-day
pub fn clock_format_date(date: CalendarDate) -> String {
    // Return the zero-padded text - Purpose: The form used in waivers and options
    format!("{:04}-{:02}-{:02}", date.year, date.month, date.day)
}

// Implement the clock for the system clock - Purpose: Provide the real date
impl Clock for SystemClock {
    // Define the function - Purpose: Satisfy the trait
    fn clock_today(&self) -> CalendarDate {
        // Read seconds since the epoch - Purpose: The only source of the real time
        let seconds = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|elapsed| elapsed.as_secs() as i64).unwrap_or(0);
        // Return the date of that day - Purpose: Whole days only
        clock_date_from_days(seconds.div_euclid(86_400))
    }
}

// Implement the clock for the fixed clock - Purpose: Provide a chosen date
impl Clock for FixedClock {
    // Define the function - Purpose: Satisfy the trait
    fn clock_today(&self) -> CalendarDate {
        // Return the stored date - Purpose: Never changes
        self.0
    }
}
