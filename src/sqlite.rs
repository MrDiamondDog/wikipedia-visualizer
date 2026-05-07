pub fn sqlite_init() -> Result<sqlite::Connection, sqlite::Error> {
    return sqlite::open("wikipedia-links.sqlite");
}