# Meridian Cloud Showcase

A public multi-repo showcase fixture for `feature-map` modeling a fictional developer platform (**Meridian Cloud**) with 142 features across 8 product areas, 18 infrastructure resources, and 6 repositories.

## Try it

Launch the interactive constellation viewer:

```bash
feature-map view --config examples/showcase/feature-map.yaml --open
```

Inspect health, validate records, or search from the CLI:

```bash
feature-map health --config examples/showcase/feature-map.yaml
feature-map validate --config examples/showcase/feature-map.yaml
feature-map search "session verification" --config examples/showcase/feature-map.yaml
```

Inside the viewer, try pressing `3` (**Blast Radius**) and clicking **Primary PostgreSQL Cluster** (`db-postgres-primary`) to trace direct, service-mediated, and transitive downstream impact across features and areas, or press `⌘K` / `Ctrl+K` to search routes, code paths, infra, repos, and `@owners`.
