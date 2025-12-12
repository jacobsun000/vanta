fn main(): i32 {
    let a: i32 = 0;

    for (i in 1..128) {
        a = i;
        if (i == 64) {
            break;
        }
    }
    return a;
}
