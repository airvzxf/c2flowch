/* Two gotos to the same label: the second joins the first one's line. */
int p(int x) {
retry:
    if (x > 10) {
        x -= 3;
        goto retry;
    } else {
        x++;
        if (x > 9) goto retry;
    }
    return x;
}
