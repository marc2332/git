def --env --wrapped mg [...args] {
    let out = (do -i { ^marcgit ...$args })
    let rc = $env.LAST_EXIT_CODE
    let trimmed = ($out | default "" | str trim)
    if $rc == 0 and ($trimmed | is-not-empty) and (not ($trimmed | str contains "\n")) and ($trimmed | path type) == "dir" {
        cd $trimmed
    } else if ($trimmed | is-not-empty) {
        print $trimmed
    }
}
