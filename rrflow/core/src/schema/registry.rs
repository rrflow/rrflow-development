//! The runtime schema registry.

use super::*;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RuntimeSchemaRegistry {
    pub revision: u64,
    pub migration: String,
    #[serde(default, skip_serializing_if = "RuntimeEngramOrganisation::is_default")]
    pub organisation: RuntimeEngramOrganisation,
    /// Sole logical-model authority for every schema-bound table. Specialized
    /// maps below add family-specific constraints; they never create a table
    /// or infer its model.
    pub tables: BTreeMap<RuntimeType, RuntimeTableSchema>,
    #[serde(default)]
    pub records: BTreeMap<RuntimeType, RuntimeRecordSchema>,
    #[serde(default)]
    pub relations: BTreeMap<RuntimeType, RuntimeRelationSchema>,
    #[serde(default)]
    pub events: BTreeMap<RuntimeType, RuntimeEventSchema>,
    /// Named values a query reads as `$name`, kept with the schema.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub parameters: BTreeMap<String, RuntimeParameter>,
}

impl RuntimeSchemaRegistry {
    pub fn empty(revision: u64, migration: impl Into<String>) -> Self {
        Self {
            revision,
            migration: migration.into(),
            organisation: RuntimeEngramOrganisation::default(),
            tables: BTreeMap::new(),
            records: BTreeMap::new(),
            relations: BTreeMap::new(),
            events: BTreeMap::new(),
            parameters: BTreeMap::new(),
        }
    }

    /// Defines one strict record-like table and its specialized constraints as
    /// one in-memory authoring operation. A new schema revision may replace an
    /// existing definition in the same family, but cannot silently change the
    /// mutation family represented by a table identity.
    pub fn define_record_table(
        &mut self,
        kind: RuntimeType,
        model: RuntimeLogicalModel,
        schema: RuntimeRecordSchema,
    ) -> Result<bool> {
        if !model.is_record_like() {
            return invalid(format!(
                "record table type {kind} cannot use non-record model {model:?}"
            ));
        }
        self.reject_family_conflict(&kind, RuntimeMutationFamily::Record)?;
        let table = RuntimeTableSchema::strict(model);
        let changed =
            self.tables.get(&kind) != Some(&table) || self.records.get(&kind) != Some(&schema);
        self.tables.insert(kind.clone(), table);
        self.records.insert(kind, schema);
        Ok(changed)
    }

    /// Defines one strict graph-relation table and its endpoint/cardinality
    /// constraints as one in-memory authoring operation.
    pub fn define_relation_table(
        &mut self,
        kind: RuntimeType,
        schema: RuntimeRelationSchema,
    ) -> Result<bool> {
        self.reject_family_conflict(&kind, RuntimeMutationFamily::Relation)?;
        let table = RuntimeTableSchema::strict(RuntimeLogicalModel::GraphRelation);
        let changed =
            self.tables.get(&kind) != Some(&table) || self.relations.get(&kind) != Some(&schema);
        self.tables.insert(kind.clone(), table);
        self.relations.insert(kind, schema);
        Ok(changed)
    }

    /// Defines one strict event-like table and its subject/property constraints
    /// as one in-memory authoring operation.
    pub fn define_event_table(
        &mut self,
        kind: RuntimeType,
        model: RuntimeLogicalModel,
        schema: RuntimeEventSchema,
    ) -> Result<bool> {
        if !model.is_event_like() {
            return invalid(format!(
                "event table type {kind} cannot use non-event model {model:?}"
            ));
        }
        self.reject_family_conflict(&kind, RuntimeMutationFamily::Event)?;
        let table = RuntimeTableSchema::strict(model);
        let changed =
            self.tables.get(&kind) != Some(&table) || self.events.get(&kind) != Some(&schema);
        self.tables.insert(kind.clone(), table);
        self.events.insert(kind, schema);
        Ok(changed)
    }

    fn reject_family_conflict(
        &self,
        kind: &RuntimeType,
        family: RuntimeMutationFamily,
    ) -> Result<()> {
        if self
            .tables
            .get(kind)
            .is_some_and(|table| table.model.family() != family)
            || (family != RuntimeMutationFamily::Record && self.records.contains_key(kind))
            || (family != RuntimeMutationFamily::Relation && self.relations.contains_key(kind))
            || (family != RuntimeMutationFamily::Event && self.events.contains_key(kind))
        {
            return invalid(format!(
                "table type {kind} already belongs to a different mutation family"
            ));
        }
        Ok(())
    }

    pub fn validate(&self) -> Result<()> {
        if self.revision == 0 {
            return invalid("runtime schema revision must be greater than zero");
        }
        if self.migration.trim().is_empty() {
            return invalid("runtime schema migration description must not be empty");
        }
        if self.tables.is_empty() {
            return invalid("runtime schema must declare an explicit canonical table map");
        }
        self.catalogue_tables()?;
        self.organisation.validate(&self.tables)?;
        for (kind, schema) in &self.records {
            validate_property_schema(kind, &schema.properties, schema.allow_additional_properties)?;
            for property in &schema.unique_properties {
                if !schema.properties.contains_key(property) {
                    return invalid(format!(
                        "record type {kind} declares unknown unique property {property:?}"
                    ));
                }
            }
        }
        for (kind, schema) in &self.relations {
            if schema.from.is_empty() || schema.to.is_empty() {
                return invalid(format!(
                    "relation type {kind} must declare at least one from and to endpoint type"
                ));
            }
            if schema.max_outgoing == Some(0) || schema.max_incoming == Some(0) {
                return invalid(format!(
                    "relation type {kind} cardinality limits must be greater than zero"
                ));
            }
            validate_property_schema(kind, &schema.properties, schema.allow_additional_properties)?;
        }
        for (kind, schema) in &self.events {
            validate_property_schema(kind, &schema.properties, schema.allow_additional_properties)?;
        }
        if self.parameters.len() > MAX_SCHEMA_PARAMETERS {
            return invalid(format!(
                "a schema holds at most {MAX_SCHEMA_PARAMETERS} parameters"
            ));
        }
        match self.parameters.keys().find(|name| !parameter_name(name)) {
            Some(name) => invalid(format!("invalid parameter name {name:?}")),
            None => Ok(()),
        }
    }

    /// Validates and returns the exact authoritative table catalogue. No table
    /// identity or logical model is derived from specialized constraints.
    pub fn catalogue_tables(&self) -> Result<BTreeMap<RuntimeType, RuntimeTableSchema>> {
        for kind in self.records.keys() {
            validate_specialized_table(&self.tables, kind, RuntimeMutationFamily::Record)?;
        }
        for kind in self.relations.keys() {
            validate_specialized_table(&self.tables, kind, RuntimeMutationFamily::Relation)?;
        }
        for kind in self.events.keys() {
            validate_specialized_table(&self.tables, kind, RuntimeMutationFamily::Event)?;
        }
        for (kind, table) in &self.tables {
            validate_table(kind, table)?;
            let specialized = match table.model.family() {
                RuntimeMutationFamily::Record => self.records.contains_key(kind),
                RuntimeMutationFamily::Relation => self.relations.contains_key(kind),
                RuntimeMutationFamily::Event => self.events.contains_key(kind),
                RuntimeMutationFamily::Vector
                | RuntimeMutationFamily::Series
                | RuntimeMutationFamily::Geo
                | RuntimeMutationFamily::Object
                | RuntimeMutationFamily::Claim => false,
            };
            match (table.mode, table.model.family(), specialized) {
                (
                    RuntimeSchemaMode::Strict,
                    RuntimeMutationFamily::Record
                    | RuntimeMutationFamily::Relation
                    | RuntimeMutationFamily::Event,
                    false,
                ) => {
                    return invalid(format!(
                        "strict table type {kind} lacks its specialized {:?} schema",
                        table.model.family()
                    ));
                }
                (
                    RuntimeSchemaMode::Schemaless,
                    RuntimeMutationFamily::Record
                    | RuntimeMutationFamily::Relation
                    | RuntimeMutationFamily::Event,
                    true,
                ) => {
                    return invalid(format!(
                        "schemaless table type {kind} also declares a strict specialized schema"
                    ));
                }
                _ => {}
            }
        }
        Ok(self.tables.clone())
    }
}
