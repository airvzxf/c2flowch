/* A `break` inside an `if`, before a last case that falls out of the switch. */
int g(int n) {
    switch (n) {
    case 2:
        if (n > 3) break;
        return n;
    default:
        n++;
    }
    return 0;
}
