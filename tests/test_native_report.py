"""Validate the manual report envelope without requiring a card or seat."""
from pathlib import Path
import runpy
import unittest

annotate = runpy.run_path(str(Path(__file__).resolve().parents[1] / 'scripts/native-report.py'))['annotate']


class Evidence(unittest.TestCase):
    report = {'checks': {'startup':'PASS','hotplug':'NOT RUN'}, 'observed_enabled_modes':{'DP-1':[800,600,60000]}}

    def test_separate_observations(self):
        result = annotate(self.report, {'checks':{'hotplug':'NOT AVAILABLE'}})
        self.assertEqual(result['checks'], self.report['checks'])
        self.assertEqual(result['manual_observations']['checks']['hotplug'],'NOT AVAILABLE')

    def test_no_overrides_or_private_fields(self):
        for bad in [{'checks':{'startup':'PASS'}},{'serial':'not collected'},
                    {'visible_dimensions':{'unknown':[800,600]}},{'checks':{'hotplug':'maybe'}}]:
            with self.assertRaises(ValueError):
                annotate(self.report,bad)


if __name__=='__main__': unittest.main()
