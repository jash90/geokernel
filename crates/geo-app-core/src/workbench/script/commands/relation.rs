// Translated from GeoGebra's CmdRelation.java at
// 112919f2d450ec7430a5cd3b65dba226fdc43b74.
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed under EUPL 1.2.

use super::{Command, Workbench};

pub(super) const COMMAND: Command = Command {
    name: "Relation",
    run: Workbench::open_script_relation,
};
