---
id: billing.coupon-redemption
name: "Promo Code & Startup Credits"
area: billing
status: unverified
owner: maya
primary_repo: meridian-api
repos:
  - meridian-api
surfaces:
  - "api"
  - "web"
  - kind: route
    name: "POST /v1/billing/coupons/redeem"
paths:
  - repo: meridian-api
    prefix: "src/billing/coupons/"
checks:
  - name: "billing-coupon-redemption-canary"
    run: "in meridian-api: cargo test --test billing_coupon_redemption_canary -- --ignored"
depends_on:
  - billing.checkout
runs_on:
  - service-billing-engine
verified_at: "2026-12-10"
verified_commit: "meridian-api@3acbc02"
---

# Promo Code & Startup Credits

Validates promotional codes, expiration rules, and partner credit grants during checkout or renewal.
