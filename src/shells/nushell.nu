def --env --wrapped mg [...args] {
    let out = try { ^marcgit ...$args } catch { null }
    if $out == null { return }
    let trimmed = ($out | str trim)
    if ($trimmed | is-not-empty) and (not ($trimmed | str contains "\n")) and ($trimmed | path type) == "dir" {
        cd $trimmed
    } else if ($trimmed | is-not-empty) {
        print $trimmed
    }
}
