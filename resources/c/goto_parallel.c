/* Two goto lines that run side by side keep a blank column between them. */
int k(int x) {
again:
    if (x > 10) goto out;
    x *= 2;
    goto again;
out:
    return x;
}
