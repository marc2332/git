function mg
    set -l out (command marcgit $argv)
    set -l rc $status
    if test (count $out) -eq 1; and test -d "$out[1]"
        cd $out[1]
    else if test -n "$out"
        for line in $out
            echo $line
        end
    end
    return $rc
end
