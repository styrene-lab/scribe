import pathlib
import subprocess
import unittest

import yaml


ROOT = pathlib.Path(__file__).resolve().parents[1]
OVERLAY = ROOT / "deploy" / "kubernetes" / "overlays" / "brutus"


def render():
    result = subprocess.run(
        ["kubectl", "kustomize", str(OVERLAY)],
        check=True,
        capture_output=True,
        text=True,
    )
    return [document for document in yaml.safe_load_all(result.stdout) if document]


class BrutusOverlayTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.documents = render()
        cls.by_kind_name = {
            (document["kind"], document["metadata"]["name"]): document
            for document in cls.documents
        }

    def test_all_resources_target_styrene_hub(self):
        self.assertTrue(self.documents)
        self.assertTrue(
            all(document["metadata"].get("namespace") == "styrene-hub" for document in self.documents)
        )

    def test_workloads_are_pinned_to_brutus(self):
        for kind, name in (("Deployment", "scribe"), ("Deployment", "scribe-postgresql"), ("Job", "scribe-migrate")):
            pod_spec = self.by_kind_name[(kind, name)]["spec"]["template"]["spec"]
            terms = pod_spec["affinity"]["nodeAffinity"]["requiredDuringSchedulingIgnoredDuringExecution"]["nodeSelectorTerms"]
            expressions = [expression for term in terms for expression in term["matchExpressions"]]
            self.assertIn(
                {"key": "kubernetes.io/hostname", "operator": "In", "values": ["brutus"]},
                expressions,
            )

    def test_scribe_uses_vault_projected_database_secrets(self):
        deployment = self.by_kind_name[("Deployment", "scribe")]
        env = deployment["spec"]["template"]["spec"]["containers"][0]["env"]
        self.assertEqual(env[0]["valueFrom"]["secretKeyRef"], {"name": "scribe-runtime", "key": "database-url"})
        vault_names = {
            name for kind, name in self.by_kind_name if kind == "VaultStaticSecret"
        }
        self.assertEqual(vault_names, {"scribe-database", "scribe-runtime", "scribe-migrator"})

    def test_network_policy_matches_live_namespace_layout(self):
        ingress = self.by_kind_name[("NetworkPolicy", "scribe-api-ingress")]
        ingress_namespace = ingress["spec"]["ingress"][0]["from"][0]["namespaceSelector"]["matchLabels"]
        self.assertEqual(ingress_namespace["kubernetes.io/metadata.name"], "envoy-gateway-system")

        egress = self.by_kind_name[("NetworkPolicy", "scribe-egress")]["spec"]["egress"]
        namespaces = {
            peer["namespaceSelector"]["matchLabels"]["kubernetes.io/metadata.name"]
            for rule in egress
            for peer in rule.get("to", [])
            if "namespaceSelector" in peer
        }
        self.assertIn("styrene-forge", namespaces)
        self.assertNotIn("styrene-data", namespaces)
        self.assertNotIn("styrene-identity", namespaces)

    def test_postgres_uses_local_path_persistence(self):
        pvc = self.by_kind_name[("PersistentVolumeClaim", "scribe-postgresql")]
        self.assertEqual(pvc["spec"]["storageClassName"], "local-path")
        self.assertEqual(pvc["spec"]["resources"]["requests"]["storage"], "5Gi")


if __name__ == "__main__":
    unittest.main()
