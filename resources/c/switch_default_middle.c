/* A `default` that is not the last case: its symbol closes the chain of
   cases, and its line comes back up on the right to the start of its body,
   where case 1 falls through into it. */
int t(int c) {
    int r = 0;
    switch (c) {
    case 1:
        r = 1;
    default:
        r += 10;
    case 2:
        r += 2;
        break;
    case 3:
        return 3;
    }
    return r;
}
