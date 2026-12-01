/* A loop body that never reaches its end: no empty rows below it. */
void g(int a, int b) {
    while (a--)
        if (b) continue;
        else break;
}
