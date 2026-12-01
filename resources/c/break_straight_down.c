/* A `break` with nothing below it goes straight down to the loop's or the
   switch's exit, without a detour to a side rail. */

int forever(int a, int b) {
    for (;;)
        if (a--)
            continue;
        else
            break;
    while (1) {
        if (a > 3)
            break;
        a++;
        if (b)
            continue;
        else
            break;
    }
    return 0;
}

int last_case(int n) {
    int s = 0;
    for (int i = 0; i < n; i++) {
        switch (s) {
        case 5:
            return 5;
        default:
            break;
        }
        s *= 2;
    }
    return s;
}
