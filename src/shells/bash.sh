mc() {
    local out rc
    out="$(command marcgit "$@")"
    rc=$?
    if [ -n "$out" ] && [[ "$out" != *$'\n'* ]] && [ -d "$out" ]; then
        builtin cd -- "$out"
    elif [ -n "$out" ]; then
        printf '%s\n' "$out"
    fi
    return $rc
}
