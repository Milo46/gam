fn main() {
    let password = std::env::args()
        .nth(1)
        .expect("usage: hash_password <password>");
    let hash = bcrypt::hash(&password, bcrypt::DEFAULT_COST).unwrap();
    println!("{hash}");
}
