fn main(): i32 {
    let a: i32 = 0;

    for (i in 1..5) {
        if (i % 2) {
            a = a + 1;
        }
    }
    return a;
}
