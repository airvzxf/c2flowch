/* Jump lines with no free column beside a branch or a back edge: a blank
 * column opens between them, so they never touch (`||`). */
void m(int a) {
    for (int j = 0; j < 3; j++) {
        if (a == 0) continue;
        do { a--; } while (a > 5);
    }
}

int p(int x) {
retry:
    x++;
    for (;;) {
        if (x == 5) goto done;
        x++;
        if (x > 9) goto retry;
    }
done:
    return x;
}
