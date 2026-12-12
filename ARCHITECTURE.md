# Architecture

The project is intentionally split into small pure-data stages:

1. `parser` reads five-column TSV rows, rejects malformed input, and sorts by
   chromosome/position/rsID/alleles.
2. `chunk` groups records by chromosome, selects the largest prefix that fits
   the byte ceiling including both headers, and writes the stable filename and
   range header.
3. `extract` indexes records by full rsID and renders the two built-in target
   panels, including explicit missing lists.
4. `report` writes only derived counts and a stable BLAKE3 digest.
5. `validate_written_chunks` re-reads the files and compares every canonical
   row with the sorted input.

There is no network access, no database, no telemetry, and no implicit file
discovery. The CLI receives an explicit input and output path. This makes the
tool suitable for a local workflow or an agent-controlled isolated workspace.

