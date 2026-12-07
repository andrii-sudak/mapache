# Mapping basics

What common kinds of objects usually carry, as profiles for Mapache's
analysis module: streets, main roads, buildings, addresses, shops, food
and drink, crossings and bus stops. Written for Mapache. Mapache's own pack
format, not an OWL ontology: it is a list, not a model.

Only `expected` and `optional` keys: when the pack is on, a missing key
is information in the validator, never a warning. Alternatives
(`addr:street|addr:place`) and prefixes (`sidewalk|sidewalk:*`) count
any of them.

- Authors: Mapache contributors
- Licence: CC0-1.0
